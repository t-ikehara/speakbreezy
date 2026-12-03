use std::sync::{mpsc, Arc, Mutex};

use handy_recorder::{AudioChunk, Sink};

use crate::audio_toolkit::{
    audio::AudioVisualiser,
    constants,
    vad::{VadFrame, VoiceActivityDetector},
};

/// How 16 kHz mono frames should be filtered for one recording session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VadPolicy {
    /// Bypass VAD and forward every frame.
    Disabled,
    /// Current offline-tuned VAD profile.
    Offline,
    /// VAD profile with a longer post-speech tail for streaming-capable models.
    Streaming,
}

/// A single VAD engine plus the two hangover-tail lengths its smoothing wrapper
/// should use. The offline and streaming policies are never active
/// concurrently, so one detector is reconfigured per recording rather than
/// kept as two resident engines.
pub struct CaptureVad {
    detector: Box<dyn VoiceActivityDetector>,
    offline_hangover_frames: usize,
    streaming_hangover_frames: usize,
}

impl CaptureVad {
    pub fn new(
        detector: Box<dyn VoiceActivityDetector>,
        offline_hangover_frames: usize,
        streaming_hangover_frames: usize,
    ) -> Self {
        assert!(
            detector.frame_samples() > 0,
            "VAD frame size must be non-zero"
        );
        Self {
            detector,
            offline_hangover_frames,
            streaming_hangover_frames,
        }
    }

    /// Samples per detector frame; the recorder delivers chunks of this size.
    pub fn frame_samples(&self) -> usize {
        self.detector.frame_samples()
    }

    /// Post-speech hangover tail (in detector frames) for the given policy.
    /// `Disabled` never reaches the detector, so it maps to the offline value.
    fn hangover_for(&self, policy: VadPolicy) -> usize {
        match policy {
            VadPolicy::Streaming => self.streaming_hangover_frames,
            VadPolicy::Offline | VadPolicy::Disabled => self.offline_hangover_frames,
        }
    }
}

/// Receives spectrum levels for the recording overlay.
pub type LevelCallback = Arc<dyn Fn(Vec<f32>) + Send + Sync + 'static>;
/// Receives each 16 kHz mono frame that passes the recording's VAD policy, in
/// order. Used to feed live streaming transcription as audio arrives.
pub type AudioFrameCallback = Arc<dyn Fn(&[f32]) + Send + Sync + 'static>;

/// What a finished recording hands back.
pub struct CapturedAudio {
    /// 16 kHz mono samples that passed the VAD policy.
    pub samples: Vec<f32>,
    /// Every sample received (pre-VAD) was exactly zero, e.g. a muted mic.
    /// False when no audio arrived at all.
    pub input_silent: bool,
    /// The detector the recording borrowed, for the next one.
    pub vad: CaptureVad,
}

/// One recording's consumer of 16 kHz mono audio from handy-recorder. Runs on
/// the recorder's delivery thread, never the real-time audio thread, so it
/// can run VAD inline. Chunks are exactly one VAD frame long.
pub struct CaptureSink {
    vad: CaptureVad,
    policy: VadPolicy,
    visualizer: AudioVisualiser,
    on_levels: LevelCallback,
    on_audio: AudioFrameCallback,
    /// Signalled on the first chunk: the device is delivering audio. Silence
    /// counts; readiness is not speech.
    ready: Option<mpsc::Sender<()>>,
    samples: Vec<f32>,
    heard_sound: bool,
    /// SpeakBreezy: frames dropped as noise since the last kept one.
    trailing_noise_frames: usize,
    /// SpeakBreezy: a copy of `samples` readable while the recorder still
    /// holds the sink, for when stopping it stalls.
    mirror: Option<Arc<CaptureMirror>>,
}

/// SpeakBreezy: a recording's kept samples so far, shared with its owner.
#[derive(Default)]
pub struct CaptureMirror {
    inner: Mutex<MirrorInner>,
}

#[derive(Default)]
struct MirrorInner {
    samples: Vec<f32>,
    detached: bool,
}

impl CaptureMirror {
    /// The samples so far. From then on the recording, which its owner has
    /// gone on without, no longer feeds the live decode or the overlay.
    pub fn detach(&self) -> Vec<f32> {
        let mut inner = self.lock();
        inner.detached = true;
        inner.samples.clone()
    }

    /// Adds a kept frame; whether the recording still has its owner.
    fn push(&self, frame: &[f32]) -> bool {
        let mut inner = self.lock();
        inner.samples.extend_from_slice(frame);
        !inner.detached
    }

    fn attached(&self) -> bool {
        !self.lock().detached
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, MirrorInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// SpeakBreezy: about how long the speaker had been quiet when the recording
/// stopped, in detector frames. Kept frames run on for the hangover after the
/// last voiced frame, so a stop during it counts the hangover used so far,
/// and a stop after it counts the whole hangover plus the noise dropped since.
pub fn quiet_frames_at_stop(
    in_speech: bool,
    hangover_frames: usize,
    hangover_left: usize,
    trailing_noise_frames: usize,
) -> usize {
    if in_speech {
        hangover_frames.saturating_sub(hangover_left)
    } else {
        hangover_frames + trailing_noise_frames
    }
}

/// Spectrum window at 16 kHz: 32 ms, near the overlay's ~30 Hz refresh.
const VISUALIZER_WINDOW: usize = 512;
const VISUALIZER_BUCKETS: usize = 16;

impl CaptureSink {
    /// A sink for one recording. Resets the detector and applies the policy's
    /// hangover tail, so no state carries over from the previous recording.
    pub fn new(
        mut vad: CaptureVad,
        policy: VadPolicy,
        on_levels: LevelCallback,
        on_audio: AudioFrameCallback,
        ready: mpsc::Sender<()>,
    ) -> Self {
        if policy != VadPolicy::Disabled {
            let hangover = vad.hangover_for(policy);
            vad.detector.set_hangover_frames(hangover);
            vad.detector.reset();
        }
        Self {
            vad,
            policy,
            visualizer: AudioVisualiser::new(
                constants::WHISPER_SAMPLE_RATE,
                VISUALIZER_WINDOW,
                VISUALIZER_BUCKETS,
                400.0,
                4000.0,
            ),
            on_levels,
            on_audio,
            ready: Some(ready),
            samples: Vec::new(),
            heard_sound: false,
            trailing_noise_frames: 0,
            mirror: None,
        }
    }

    /// SpeakBreezy: also copies every kept frame into `mirror`.
    pub fn with_mirror(mut self, mirror: Arc<CaptureMirror>) -> Self {
        self.mirror = Some(mirror);
        self
    }

    /// The detector, from a sink that never recorded (its start failed).
    pub fn into_vad(self) -> CaptureVad {
        self.vad
    }

    /// SpeakBreezy: frames of quiet before now (see [`quiet_frames_at_stop`]),
    /// once something was kept and when the detector reports its state.
    fn quiet_frames(&self) -> Option<usize> {
        if self.policy == VadPolicy::Disabled || self.samples.is_empty() {
            return None;
        }
        let report = self.vad.detector.tail_report()?;
        Some(quiet_frames_at_stop(
            report.in_speech,
            self.vad.hangover_for(self.policy),
            report.hangover_counter,
            self.trailing_noise_frames,
        ))
    }

    /// Hands back the recording and the detector. Logs what VAD still held
    /// back when the recording stopped.
    pub fn finish(self) -> CapturedAudio {
        // Diagnostic for audio still withheld when capture stopped; it is not
        // conclusive in either direction.
        if self.policy != VadPolicy::Disabled {
            if let Some(report) = self.vad.detector.tail_report() {
                log::debug!(
                    "VAD at stop: withheld tail {} frames (~{}ms, {} voiced), in_speech={}, onset_counter={}, hangover_counter={}",
                    report.withheld_frames,
                    report.withheld_frames * self.vad.frame_samples() * 1000
                        / constants::WHISPER_SAMPLE_RATE as usize,
                    report.withheld_voiced_frames,
                    report.in_speech,
                    report.onset_counter,
                    report.hangover_counter
                );
            }
            // SpeakBreezy: how long a pause before the stop would leave for
            // transcribing ahead of it.
            if let Some(quiet) = self.quiet_frames() {
                log::info!(
                    "Quiet for ~{}ms before the recording stopped",
                    quiet * self.vad.frame_samples() * 1000
                        / constants::WHISPER_SAMPLE_RATE as usize
                );
            }
        }
        CapturedAudio {
            samples: self.samples,
            // `ready` is spent on the first chunk, so `None` means audio came.
            input_silent: self.ready.is_none() && !self.heard_sound,
            vad: self.vad,
        }
    }

    fn emit(
        samples: &mut Vec<f32>,
        mirror: &Option<Arc<CaptureMirror>>,
        on_audio: &AudioFrameCallback,
        frame: &[f32],
    ) {
        samples.extend_from_slice(frame);
        let attached = mirror.as_ref().is_none_or(|mirror| mirror.push(frame));
        if attached {
            on_audio(frame);
        }
    }
}

impl Sink for CaptureSink {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        if let Some(ready) = self.ready.take() {
            let _ = ready.send(());
        }
        if !self.heard_sound && !chunk.is_digital_silence() {
            self.heard_sound = true;
        }

        // Mono by construction: the recorder mixes down or picks one channel.
        let real = &chunk.samples[..chunk.valid_frames];
        if let Some(levels) = self.visualizer.feed(real) {
            if self.mirror.as_ref().is_none_or(|mirror| mirror.attached()) {
                (self.on_levels)(levels);
            }
        }

        if self.policy == VadPolicy::Disabled {
            Self::emit(&mut self.samples, &self.mirror, &self.on_audio, real);
            return;
        }

        // The detector needs whole frames, so the final chunk goes in with its
        // zero padding; at most one frame of silence reaches the recording.
        match self
            .vad
            .detector
            .push_frame(chunk.samples)
            .unwrap_or(VadFrame::Speech(chunk.samples))
        {
            VadFrame::Speech(frame) => {
                self.trailing_noise_frames = 0;
                Self::emit(&mut self.samples, &self.mirror, &self.on_audio, frame)
            }
            VadFrame::Noise => self.trailing_noise_frames += 1,
        }
    }
}

#[cfg(test)]
mod tests;
