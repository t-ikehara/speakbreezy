use super::{AudioFrameCallback, CaptureSink, CaptureVad, LevelCallback, VadPolicy};
use crate::audio_toolkit::vad::{VadFrame, VoiceActivityDetector};
use handy_recorder::{AudioChunk, Sink};
use std::sync::{mpsc, Arc, Mutex};

/// Keeps frames whose first sample is non-zero, and records how the sink
/// configured it.
#[derive(Default)]
struct ScriptedVad {
    frame_samples: usize,
    hangover: Arc<Mutex<Option<usize>>>,
    resets: Arc<Mutex<usize>>,
}

impl VoiceActivityDetector for ScriptedVad {
    fn push_frame<'a>(&'a mut self, frame: &'a [f32]) -> anyhow::Result<VadFrame<'a>> {
        Ok(if frame[0] != 0.0 {
            VadFrame::Speech(frame)
        } else {
            VadFrame::Noise
        })
    }

    fn frame_samples(&self) -> usize {
        self.frame_samples
    }

    fn set_hangover_frames(&mut self, frames: usize) {
        *self.hangover.lock().unwrap() = Some(frames);
    }

    fn reset(&mut self) {
        *self.resets.lock().unwrap() += 1;
    }
}

const FRAME: usize = 4;

struct Harness {
    sink: CaptureSink,
    ready: mpsc::Receiver<()>,
    fed: Arc<Mutex<Vec<f32>>>,
    hangover: Arc<Mutex<Option<usize>>>,
    resets: Arc<Mutex<usize>>,
}

fn harness(policy: VadPolicy) -> Harness {
    let vad = ScriptedVad {
        frame_samples: FRAME,
        ..Default::default()
    };
    let hangover = Arc::clone(&vad.hangover);
    let resets = Arc::clone(&vad.resets);
    let fed = Arc::new(Mutex::new(Vec::new()));
    let on_audio: AudioFrameCallback = {
        let fed = Arc::clone(&fed);
        Arc::new(move |frame: &[f32]| fed.lock().unwrap().extend_from_slice(frame))
    };
    let on_levels: LevelCallback = Arc::new(|_| {});
    let (ready_tx, ready) = mpsc::channel();
    let sink = CaptureSink::new(
        CaptureVad::new(Box::new(vad), 10, 20),
        policy,
        on_levels,
        on_audio,
        ready_tx,
    );
    Harness {
        sink,
        ready,
        fed,
        hangover,
        resets,
    }
}

fn chunk(samples: &[f32], valid_frames: usize) -> AudioChunk<'_> {
    AudioChunk {
        samples,
        sample_rate: 16_000,
        channels: 1,
        valid_frames,
    }
}

#[test]
fn readiness_fires_once_on_the_first_chunk() {
    let mut h = harness(VadPolicy::Disabled);
    assert!(h.ready.try_recv().is_err());

    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));

    assert!(h.ready.try_recv().is_ok());
    // The sender is gone after the first chunk, so a second signal can't come.
    assert_eq!(h.ready.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[test]
fn readiness_waiter_wakes_when_a_recording_ends_without_audio() {
    let h = harness(VadPolicy::Offline);
    let _ = h.sink.finish();
    assert!(h.ready.recv().is_err());
}

#[test]
fn disabled_vad_keeps_every_real_sample_and_drops_padding() {
    let mut h = harness(VadPolicy::Disabled);
    h.sink.process_chunk(chunk(&[1.0, 0.0, 2.0, 0.0], FRAME));
    // Final chunk: one real frame, three of zero padding.
    h.sink.process_chunk(chunk(&[3.0, 0.0, 0.0, 0.0], 1));

    let expected = vec![1.0, 0.0, 2.0, 0.0, 3.0];
    assert_eq!(*h.fed.lock().unwrap(), expected);
    assert_eq!(h.sink.finish().samples, expected);
    assert_eq!(
        *h.resets.lock().unwrap(),
        0,
        "a disabled policy leaves VAD alone"
    );
}

#[test]
fn a_recording_of_only_zeros_is_silent_input() {
    let mut h = harness(VadPolicy::Offline);
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    assert!(h.sink.finish().input_silent);
}

#[test]
fn a_recording_stopped_before_any_audio_is_not_silent_input() {
    // A quick tap that ends before the device delivers its first chunk says
    // nothing about the microphone.
    let h = harness(VadPolicy::Offline);
    assert!(!h.sink.finish().input_silent);
}

#[test]
fn sound_counts_even_when_vad_drops_it() {
    let mut h = harness(VadPolicy::Offline);
    // Noise to the detector (its first sample is zero), but not silence.
    h.sink.process_chunk(chunk(&[0.0, 0.01, 0.0, 0.0], FRAME));
    let captured = h.sink.finish();
    assert!(captured.samples.is_empty());
    assert!(!captured.input_silent);
}

#[test]
fn vad_keeps_speech_frames_only() {
    let mut h = harness(VadPolicy::Offline);
    h.sink.process_chunk(chunk(&[1.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[2.0; FRAME], FRAME));

    let expected = [[1.0; FRAME], [2.0; FRAME]].concat();
    assert_eq!(*h.fed.lock().unwrap(), expected);
    assert_eq!(h.sink.finish().samples, expected);
}

#[test]
fn each_recording_resets_the_detector_with_its_policys_hangover() {
    let offline = harness(VadPolicy::Offline);
    assert_eq!(*offline.hangover.lock().unwrap(), Some(10));
    assert_eq!(*offline.resets.lock().unwrap(), 1);

    let streaming = harness(VadPolicy::Streaming);
    assert_eq!(*streaming.hangover.lock().unwrap(), Some(20));
    assert_eq!(*streaming.resets.lock().unwrap(), 1);
}

#[test]
fn finish_returns_the_detector_for_the_next_recording() {
    let h = harness(VadPolicy::Offline);
    let captured = h.sink.finish();
    assert_eq!(captured.vad.frame_samples(), FRAME);
    assert_eq!(captured.vad.hangover_for(VadPolicy::Streaming), 20);
}

#[test]
fn quiet_counts_the_hangover_used_and_the_noise_after_it() {
    use super::quiet_frames_at_stop;
    // Stopped on a voiced frame.
    assert_eq!(quiet_frames_at_stop(true, 15, 15, 0), 0);
    // Stopped 5 frames into the hangover.
    assert_eq!(quiet_frames_at_stop(true, 15, 10, 0), 5);
    // Stopped 8 frames after the hangover ran out.
    assert_eq!(quiet_frames_at_stop(false, 15, 0, 8), 23);
}

#[test]
fn quiet_follows_the_smoothing_detector() {
    use crate::audio_toolkit::vad::SmoothedVad;
    // One voiced frame, then `silent` frames of silence; a 3-frame hangover.
    for (silent, quiet) in [(0, 0), (2, 2), (3, 3), (5, 5)] {
        let inner = ScriptedVad {
            frame_samples: FRAME,
            ..Default::default()
        };
        let vad = SmoothedVad::new(Box::new(inner), 1, 3, 1);
        let (ready_tx, _ready) = mpsc::channel();
        let mut sink = CaptureSink::new(
            CaptureVad::new(Box::new(vad), 3, 5),
            VadPolicy::Offline,
            Arc::new(|_| {}),
            Arc::new(|_: &[f32]| {}),
            ready_tx,
        );
        sink.process_chunk(chunk(&[1.0; FRAME], FRAME));
        for _ in 0..silent {
            sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
        }
        assert_eq!(sink.quiet_frames(), Some(quiet), "after {silent} silent");
    }
}

#[test]
fn the_mirror_holds_the_kept_samples_before_the_recording_ends() {
    for policy in [VadPolicy::Offline, VadPolicy::Disabled] {
        let h = harness(policy);
        let mirror = Arc::new(super::CaptureMirror::default());
        let mut sink = h.sink.with_mirror(Arc::clone(&mirror));
        sink.process_chunk(chunk(&[1.0; FRAME], FRAME));
        sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
        sink.process_chunk(chunk(&[2.0; FRAME], FRAME));
        let so_far = mirror.detach();
        assert_eq!(so_far, sink.finish().samples, "{policy:?}");
    }
}

#[test]
fn a_detached_recording_stops_feeding_the_live_decode_and_overlay() {
    let levels = Arc::new(Mutex::new(0usize));
    let on_levels: LevelCallback = {
        let levels = Arc::clone(&levels);
        Arc::new(move |_| *levels.lock().unwrap() += 1)
    };
    let fed = Arc::new(Mutex::new(Vec::new()));
    let on_audio: AudioFrameCallback = {
        let fed = Arc::clone(&fed);
        Arc::new(move |frame: &[f32]| fed.lock().unwrap().extend_from_slice(frame))
    };
    let (ready_tx, _ready) = mpsc::channel();
    let mirror = Arc::new(super::CaptureMirror::default());
    let mut sink = CaptureSink::new(
        CaptureVad::new(
            Box::new(ScriptedVad {
                frame_samples: super::VISUALIZER_WINDOW,
                ..Default::default()
            }),
            10,
            20,
        ),
        VadPolicy::Disabled,
        on_levels,
        on_audio,
        ready_tx,
    )
    .with_mirror(Arc::clone(&mirror));
    let frame = vec![0.5; super::VISUALIZER_WINDOW];

    sink.process_chunk(chunk(&frame, frame.len()));
    let before = (fed.lock().unwrap().len(), *levels.lock().unwrap());
    assert_eq!(before.0, frame.len());
    assert!(before.1 > 0, "the overlay got levels while attached");

    assert_eq!(mirror.detach(), frame);
    sink.process_chunk(chunk(&frame, frame.len()));
    assert_eq!(
        (fed.lock().unwrap().len(), *levels.lock().unwrap()),
        before,
        "nothing reaches the live decode or the overlay once detached"
    );
    // The recording itself still keeps it, for the late stop's log.
    assert_eq!(sink.finish().samples.len(), frame.len() * 2);
}
