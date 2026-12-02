//! The quadrature scope: a mid/side Lissajous display of the output. Vertical is the mid
//! `M = (L + R)/2`, horizontal the side `S = (L − R)/2` with `+S` to the left, so left-only
//! content (`L = M + S`) lies on the upper-left diagonal and right-only content on the
//! upper-right one. Both axes share one gain: a pure tone is a vertical line at 0 % width, an
//! ellipse with axis ratio `tan(θ/2)` in between and a circle at 100 %.
//!
//! The display shows the output low-passed at 100 Hz (24 dB/oct, or at the focus high edge
//! when that is lower), so the harmonics of a bass line do not bend the shape: for a sum of
//! tones the trajectory is legitimately not a circle. The trace fades with age like a phosphor
//! screen, fully bright for the newest 60 ms (more than one period at 20 Hz) so a periodic
//! signal shows no open end.

use super::theme::{self, ACCENT, COOL, GRID, TEXT_FAINT, TRACK};
use crate::telemetry::{Feed, scope_step};
use egui::{Align2, Pos2, Shape, Stroke, Ui, pos2, vec2};
use orthogon_dsp::iir::sections::Biquad;
use std::collections::VecDeque;

/// Cut-off of the display low-pass in Hz.
pub const LOWPASS_HZ: f64 = 100.0;
/// Age up to which the trace is fully bright, in seconds.
const BRIGHT_S: f64 = 0.060;
/// Age at which the trace has faded out, in seconds.
const FADE_S: f64 = 0.150;

/// Two cascaded Butterworth sections (a fourth-order Linkwitz–Riley low-pass) per channel.
#[derive(Debug, Clone, Copy)]
struct Lowpass {
    key: (f64, f64),
    sections: [Biquad; 2],
    state: [[f64; 2]; 4],
}

impl Lowpass {
    fn new(rate: f64, fc: f64) -> Self {
        let s = Biquad::butter2_lowpass(fc, rate);
        Self {
            key: (rate, fc),
            sections: [s, s],
            state: [[0.0; 2]; 4],
        }
    }

    /// Filters one (left, right) frame (transposed direct form II per section and channel).
    fn run(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let mut out = [0.0f32; 2];
        for (ch, x) in frame.into_iter().enumerate() {
            let mut v = f64::from(x);
            for (k, s) in self.sections.iter().enumerate() {
                let z = &mut self.state[2 * ch + k];
                let y = s.b0 * v + z[0];
                z[0] = s.b1 * v - s.a1 * y + z[1];
                z[1] = s.b2 * v - s.a2 * y;
                v = y;
            }
            out[ch] = v as f32;
        }
        out
    }
}

/// Scope state: the newest (filtered) samples and the display gain.
#[derive(Debug)]
pub struct Scope {
    samples: VecDeque<[f32; 2]>,
    rate: f64,
    lowpass: Option<Lowpass>,
    gain: f32,
    incoming: Vec<[f32; 2]>,
}

impl Default for Scope {
    fn default() -> Self {
        Self {
            samples: VecDeque::new(),
            rate: 12_000.0,
            lowpass: None,
            gain: 0.0,
            incoming: Vec::new(),
        }
    }
}

/// Mid/side of a frame, in display orientation: `+S` to the left (negative screen x), `M`
/// upwards (negative screen y).
fn to_screen(frame: [f32; 2]) -> egui::Vec2 {
    let [l, r] = frame;
    let (m, s) = (0.5 * (l + r), 0.5 * (l - r));
    vec2(-s, -m)
}

impl Scope {
    /// Takes the samples received since the last frame and low-passes them at `fc` Hz.
    pub fn update(&mut self, feed: &mut Feed, sample_rate: f64, fc: f64) {
        self.rate = sample_rate / scope_step(sample_rate) as f64;
        self.incoming.clear();
        feed.drain_scope(&mut self.incoming);
        self.push(fc);
    }

    /// Adds raw frames directly (for tests).
    #[cfg(test)]
    pub fn push_frames(&mut self, frames: &[[f32; 2]], rate: f64, fc: f64) {
        self.rate = rate;
        self.incoming.clear();
        self.incoming.extend_from_slice(frames);
        self.push(fc);
    }

    fn push(&mut self, fc: f64) {
        let fc = fc.min(0.45 * self.rate);
        let rate = self.rate;
        let lp = self.lowpass.get_or_insert_with(|| Lowpass::new(rate, fc));
        if lp.key != (rate, fc) {
            *lp = Lowpass::new(rate, fc);
        }
        for &f in &self.incoming {
            self.samples.push_back(lp.run(f));
        }
        let keep = (FADE_S * rate).ceil() as usize;
        while self.samples.len() > keep {
            self.samples.pop_front();
        }
    }

    /// Whether there is anything to show (some sample above −90 dBFS).
    pub fn active(&self) -> bool {
        self.samples
            .iter()
            .any(|s| s[0].abs().max(s[1].abs()) > 3e-5)
    }

    /// The trace in screen coordinates for a circle of `radius` at `center`, with the gain
    /// that maps the largest excursion to 85 % of the radius (no smoothing).
    #[cfg(test)]
    pub fn points(&self, center: Pos2, radius: f32) -> Vec<Pos2> {
        let peak = self
            .samples
            .iter()
            .map(|&f| to_screen(f).length())
            .fold(0.0f32, f32::max);
        if peak < 3e-5 {
            return Vec::new();
        }
        let gain = 0.85 * radius / peak;
        self.samples
            .iter()
            .map(|&f| center + to_screen(f) * gain)
            .collect()
    }

    /// Draws the scope in a circle of radius `radius` at `center`. `dt` is the frame time, for
    /// the automatic gain.
    pub fn draw(&mut self, ui: &Ui, center: Pos2, radius: f32, dt: f32) {
        let p = ui.painter();
        // Guides: the outer circle, the mono axis, the side axis and the L/R diagonals.
        p.circle_stroke(center, radius, Stroke::new(1.0, TRACK));
        p.circle_stroke(center, radius * 0.5, Stroke::new(1.0, GRID));
        let c = pos2(
            p.round_to_pixel_center(center.x),
            p.round_to_pixel_center(center.y),
        );
        p.line_segment(
            [c - vec2(0.0, radius), c + vec2(0.0, radius)],
            Stroke::new(1.0, theme::fade(COOL, 0.35)),
        );
        p.line_segment(
            [c - vec2(radius, 0.0), c + vec2(radius, 0.0)],
            Stroke::new(1.0, GRID),
        );
        let d = radius * std::f32::consts::FRAC_1_SQRT_2;
        for s in [-1.0, 1.0] {
            p.line_segment(
                [c + vec2(s * d, -d), c + vec2(-s * d, d)],
                Stroke::new(1.0, GRID),
            );
        }
        let label = |pos: Pos2, text: &str, color| {
            p.text(
                pos,
                Align2::CENTER_CENTER,
                text,
                theme::font_medium(10.0),
                color,
            );
        };
        label(c + vec2(0.0, -radius - 9.0), "M", theme::fade(COOL, 0.9));
        label(c + vec2(-d - 8.0, -d - 8.0), "L", TEXT_FAINT);
        label(c + vec2(d + 8.0, -d - 8.0), "R", TEXT_FAINT);
        label(c + vec2(-radius - 10.0, 0.0), "S", TEXT_FAINT);

        // Automatic gain with a 0.4 s glide, so level changes do not jump.
        let peak = self
            .samples
            .iter()
            .map(|&f| to_screen(f).length())
            .fold(0.0f32, f32::max);
        if peak < 3e-5 {
            return;
        }
        let target = 0.85 * radius / peak;
        let k = 1.0 - (-dt / 0.4).exp();
        self.gain = if self.gain > 0.0 && self.gain.is_finite() && self.gain < 4.0 * target {
            self.gain + (target - self.gain) * k
        } else {
            target
        };
        let points: Vec<Pos2> = self
            .samples
            .iter()
            .map(|&f| {
                let v = to_screen(f) * self.gain;
                let len = v.length();
                c + if len > radius { v * (radius / len) } else { v }
            })
            .collect();
        // Phosphor-like fade by age, drawn in short overlapping pieces.
        let n = points.len();
        let piece = ((0.004 * self.rate) as usize).max(2);
        let mut start = 0;
        while start + 1 < n {
            let end = (start + piece).min(n - 1);
            let age = (n - 1 - end) as f64 / self.rate;
            let alpha = if age <= BRIGHT_S {
                1.0
            } else {
                (1.0 - (age - BRIGHT_S) / (FADE_S - BRIGHT_S)).max(0.0)
            } as f32;
            if alpha > 0.01 {
                p.add(Shape::line(
                    points[start..=end].to_vec(),
                    Stroke::new(1.5, theme::fade(ACCENT, alpha)),
                ));
            }
            start = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::params::{EngineChoice, OrthogonParams};
    use crate::telemetry;
    use crate::transport::TransportInfo;

    /// Runs the engine on a 60 Hz sine at `width` % and returns the scope's trace for a unit
    /// circle at the origin.
    fn trace(width: f32, engine_kind: EngineChoice) -> Vec<Pos2> {
        use nice_plug::prelude::Param;
        let params = OrthogonParams::default();
        // Safety: the parameter object outlives the calls.
        unsafe {
            params
                .width
                .as_ptr()
                ._internal_set_normalized_value(params.width.preview_normalized(width));
            params
                .engine
                .as_ptr()
                ._internal_set_normalized_value(params.engine.preview_normalized(engine_kind));
        }
        let fs = 48_000.0;
        let settings = params.settings();
        let mut engine = Engine::new(fs, &settings);
        let (mut tap, mut feed) = telemetry::channel();
        feed.set_open(true);
        let transport = TransportInfo {
            playing: true,
            pos_samples: None,
            loop_range: None,
        };
        let mut scope = Scope::default();
        let mut n = 0usize;
        for _ in 0..(fs as usize / 512) {
            let mut l: Vec<f32> = (0..512)
                .map(|i| (0.5 * (std::f64::consts::TAU * 60.0 * (n + i) as f64 / fs).sin()) as f32)
                .collect();
            let mut r = l.clone();
            n += 512;
            engine.process(&mut l, &mut r, &settings, &transport);
            tap.feed(&l, &r, fs);
            scope.update(&mut feed, fs, LOWPASS_HZ);
        }
        scope.points(Pos2::ZERO, 1.0)
    }

    #[test]
    fn pure_tone_geometry() {
        for engine in [EngineChoice::ZeroLatency, EngineChoice::LinearPhase] {
            // 100 %: a circle (radius constant to 1 %).
            let pts = trace(100.0, engine);
            let r: Vec<f32> = pts.iter().map(|p| p.to_vec2().length()).collect();
            let lo = r.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = r.iter().copied().fold(0.0f32, f32::max);
            assert!(
                lo / hi > 0.99,
                "{engine:?}: 100 % is not a circle ({lo} … {hi})"
            );

            // 50 %: an ellipse with side/mid axis ratio tan(22.5°).
            let pts = trace(50.0, engine);
            let x = pts.iter().map(|p| p.x.abs()).fold(0.0f32, f32::max);
            let y = pts.iter().map(|p| p.y.abs()).fold(0.0f32, f32::max);
            let want = (std::f32::consts::PI / 8.0).tan();
            assert!(
                (x / y / want - 1.0).abs() < 0.01,
                "{engine:?}: 50 % axis ratio {}, expected {want}",
                x / y
            );

            // 0 %: a vertical line.
            let pts = trace(0.0, engine);
            let x = pts.iter().map(|p| p.x.abs()).fold(0.0f32, f32::max);
            let y = pts.iter().map(|p| p.y.abs()).fold(0.0f32, f32::max);
            assert!(
                x < 1e-3 * y,
                "{engine:?}: 0 % is not a vertical line ({x} vs {y})"
            );
        }
    }

    #[test]
    fn left_only_content_is_upper_left() {
        let mut scope = Scope::default();
        // A slow positive pulse in the left channel only.
        let frames: Vec<[f32; 2]> = (0..1200)
            .map(|i| [(i as f32 / 1200.0 * std::f32::consts::PI).sin(), 0.0])
            .collect();
        scope.push_frames(&frames, 12_000.0, 100.0);
        let p = scope
            .points(Pos2::ZERO, 1.0)
            .into_iter()
            .max_by(|a, b| a.to_vec2().length().total_cmp(&b.to_vec2().length()))
            .unwrap();
        assert!(p.x < 0.0 && p.y < 0.0, "left-only content at {p:?}");
        assert!((p.x / p.y - 1.0).abs() < 0.01, "not on the diagonal: {p:?}");
    }
}
