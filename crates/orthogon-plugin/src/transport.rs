//! When to clear the processor's state because playback started, stopped or jumped.
//!
//! The host's own reset callback always clears everything (`Plugin::reset`). In addition, the
//! state is cleared when playback starts, when it stops, and when the play position jumps while
//! playing, so that audio from before the change never reaches the output. A jump from the end
//! of the host's loop back to its start is *not* a relocation: with delay compensation, the
//! output during the first latency samples after the wrap is the end of the previous pass, and
//! clearing it would cut a gap into every loop.

/// Transport state for one process call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransportInfo {
    /// Whether the transport is playing.
    pub playing: bool,
    /// Position of the first sample of the call, in samples, if the host reports it.
    pub pos_samples: Option<i64>,
    /// Active loop range `[start, end)` in samples, if the host reports one.
    pub loop_range: Option<(i64, i64)>,
}

/// Why the state was cleared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetCause {
    /// Playback started.
    Start,
    /// Playback stopped.
    Stop,
    /// The play position jumped while playing (not a loop wrap).
    Jump,
}

/// Largest position discrepancy, in samples, still treated as continuous playback (absorbs
/// rounding in hosts that report the position in seconds or beats).
pub const JUMP_TOLERANCE: i64 = 2;

/// Tracks the transport across process calls. See the module documentation.
///
/// A call that reports exactly the same position as the previous one is a later sub-block of
/// the same host buffer whose position the framework did not advance (nice-plug's CLAP wrapper
/// does so when the host sends seconds without a tempo); it continues the previous call.
#[derive(Clone, Copy, Debug, Default)]
pub struct TransportWatch {
    seen: bool,
    playing: bool,
    /// Position reported by the previous call.
    reported: Option<i64>,
    /// Position the next call should start at.
    expected: Option<i64>,
}

impl TransportWatch {
    /// Observes the transport at the start of a call of `len` samples and returns the reason
    /// to clear the state, if any. The first call after creation never asks for a reset (the
    /// host's reset has just cleared everything).
    pub fn observe(&mut self, t: &TransportInfo, len: usize) -> Option<ResetCause> {
        let cause = if !self.seen {
            None
        } else if t.playing && !self.playing {
            Some(ResetCause::Start)
        } else if !t.playing && self.playing {
            Some(ResetCause::Stop)
        } else if t.playing {
            match (self.expected, t.pos_samples) {
                (Some(expected), Some(pos))
                    if (pos - expected).abs() > JUMP_TOLERANCE
                        && Some(pos) != self.reported
                        && !is_loop_wrap(expected, pos, t.loop_range) =>
                {
                    Some(ResetCause::Jump)
                }
                _ => None,
            }
        } else {
            None
        };
        let unadvanced = self.seen && t.playing && self.playing && t.pos_samples == self.reported;
        self.expected = match (unadvanced, self.expected, t.pos_samples) {
            (true, Some(e), _) => Some(e + len as i64),
            (_, _, pos) => pos.map(|p| p + len as i64),
        };
        self.seen = true;
        self.playing = t.playing;
        self.reported = t.pos_samples;
        cause
    }
}

/// Whether moving from the `expected` position to `pos` is the host wrapping from the loop end
/// to the loop start (possibly inside the previous call).
fn is_loop_wrap(expected: i64, pos: i64, loop_range: Option<(i64, i64)>) -> bool {
    match loop_range {
        Some((start, end)) if end > start && expected >= end - JUMP_TOLERANCE => {
            (pos - (start + (expected - end))).abs() <= JUMP_TOLERANCE
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(playing: bool, pos: i64) -> TransportInfo {
        TransportInfo {
            playing,
            pos_samples: Some(pos),
            loop_range: None,
        }
    }

    /// Runs a sequence of (transport, call length) and returns the causes.
    fn run(seq: &[(TransportInfo, usize)]) -> Vec<Option<ResetCause>> {
        let mut w = TransportWatch::default();
        seq.iter().map(|(t, len)| w.observe(t, *len)).collect()
    }

    #[test]
    fn continuous_playback_never_resets() {
        let mut pos = 1000;
        let mut seq = Vec::new();
        for len in [1usize, 7, 512, 3, 4096, 1, 1, 333] {
            seq.push((at(true, pos), len));
            pos += len as i64;
        }
        assert!(run(&seq).iter().all(Option::is_none));
    }

    #[test]
    fn start_stop_and_jumps_reset() {
        let causes = run(&[
            (at(false, 0), 256),
            (at(true, 0), 256),      // start
            (at(true, 256), 256),    // continuous
            (at(true, 513), 256),    // 1 sample off: within tolerance
            (at(true, 50_000), 256), // jump forward
            (at(true, 1_000), 256),  // jump backward (no loop reported)
            (at(false, 1_256), 256), // stop
            (at(false, 9_999), 256), // stopped: position changes are irrelevant
        ]);
        use ResetCause::*;
        assert_eq!(
            causes,
            vec![
                None,
                Some(Start),
                None,
                None,
                Some(Jump),
                Some(Jump),
                Some(Stop),
                None
            ]
        );
    }

    #[test]
    fn loop_wraps_do_not_reset() {
        let lp = Some((48_000, 96_000));
        let t = |pos| TransportInfo {
            playing: true,
            pos_samples: Some(pos),
            loop_range: lp,
        };
        // Wrap at a call boundary, then inside a call (the host continues 100 samples past the
        // loop start), then a real jump while looping.
        let causes = run(&[
            (t(95_744), 256),
            (t(48_000), 256),
            (t(48_256), 96_100 - 48_256),
            (t(48_100), 256),
            (t(70_000), 256),
        ]);
        assert_eq!(causes, vec![None, None, None, None, Some(ResetCause::Jump)]);
    }

    #[test]
    fn unadvanced_sub_blocks_continue_the_buffer() {
        // One 512-sample host buffer split into 100 + 412 samples, both reporting 1000; then the
        // next buffer at 1512.
        let causes = run(&[
            (at(true, 1000), 100),
            (at(true, 1000), 412),
            (at(true, 1512), 256),
        ]);
        assert_eq!(causes, vec![None, None, None]);
    }

    #[test]
    fn first_call_does_not_reset() {
        assert_eq!(run(&[(at(true, 12_345), 64)]), vec![None]);
    }
}
