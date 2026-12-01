//! The recording pill's side of the backend (mocks/overlay-v5.html).

/// The quietest level the overlay tells apart, in the visualizer's dB.
/// `src/speakbreezy/overlay/levels.ts` decodes with the same value. A quiet
/// mic's speech peaks near -62 here, so -80 cut most of it off.
pub const LEVEL_DB_FLOOR: f32 = -120.0;

/// Maps a bucket's dB onto 0..1 over [`LEVEL_DB_FLOOR`, 0], linearly.
///
/// Upstream mapped -68..-30 dB with a gain and a curve, so speech was clipped
/// at 1 and room noise sat near 0.77, leaving the overlay nothing to scale.
/// The overlay now finds the room's noise and the speech range itself.
pub fn encode_level(db: f32) -> f32 {
    ((db - LEVEL_DB_FLOOR) / -LEVEL_DB_FLOOR).clamp(0.0, 1.0)
}

/// Whether the overlay window lets clicks through to the app below. The
/// compact pill only shows things; a notice stays clickable (a click
/// dismisses it), and so does the Live panel with its cancel button.
pub fn passes_clicks(state: &str) -> bool {
    matches!(state, "recording" | "transcribing" | "processing")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_keep_speech_apart_from_room_noise() {
        // Room tone and dictation as measured for the visualizer (visualizer.rs).
        let room = encode_level(-48.0);
        let speech = encode_level(-32.0);
        let loud = encode_level(-20.0);
        assert!(room < speech && speech < loud && loud < 1.0);
        // A quiet mic's speech (measured, 2026-12-02) still lands above zero.
        assert!(encode_level(-75.0) > 0.0);
        assert_eq!(encode_level(-120.0), 0.0);
        assert_eq!(encode_level(-150.0), 0.0);
        assert_eq!(encode_level(6.0), 1.0);
    }

    #[test]
    fn only_the_compact_session_pill_passes_clicks() {
        for state in ["recording", "transcribing", "processing"] {
            assert!(passes_clicks(state), "{state}");
        }
        for state in ["notice", "live_notice", "streaming"] {
            assert!(!passes_clicks(state), "{state}");
        }
    }
}
