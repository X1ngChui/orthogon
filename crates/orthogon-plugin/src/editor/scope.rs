//! The quadrature scope: a mid/side Lissajous display of the output. A mono signal is a
//! vertical line, a quadrature pair of equal mid and side amplitude (width 100 %) a circle;
//! left-only content lies on the upper-left diagonal, right-only on the upper-right.

use super::theme::{self, ACCENT, COOL, GRID, TEXT_FAINT, TRACK};
use crate::telemetry::Feed;
use egui::{Align2, Pos2, Shape, Stroke, Ui, pos2, vec2};
use std::collections::VecDeque;

/// Samples drawn (about 0.13 s at the scope rate: two and a half periods at 20 Hz).
const POINTS: usize = 1536;

/// Scope state: the newest samples and the display gain.
#[derive(Debug)]
pub struct Scope {
    samples: VecDeque<[f32; 2]>,
    gain: f32,
}

impl Default for Scope {
    fn default() -> Self {
        Self {
            samples: VecDeque::with_capacity(4 * POINTS),
            gain: 1.0,
        }
    }
}

impl Scope {
    /// Takes the samples received since the last frame.
    pub fn update(&mut self, feed: &mut Feed) {
        feed.drain_scope(&mut self.samples);
        while self.samples.len() > POINTS {
            self.samples.pop_front();
        }
    }

    /// Whether there is anything to show (some sample above −90 dBFS).
    pub fn active(&self) -> bool {
        self.samples
            .iter()
            .any(|s| s[0].abs().max(s[1].abs()) > 3e-5)
    }

    /// Draws the scope in a circle of radius `radius` at `center`. `dt` is the frame time, for
    /// the automatic gain.
    pub fn draw(&mut self, ui: &Ui, center: Pos2, radius: f32, dt: f32) {
        let p = ui.painter();
        // Guides: the 100 % circle, the mono axis and the L/R diagonals.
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
        label(c + vec2(radius + 10.0, 0.0), "S", TEXT_FAINT);

        // Automatic gain: the largest excursion fills 85 % of the radius, with a 0.4 s glide.
        let peak = self
            .samples
            .iter()
            .map(|&[l, r]| {
                let (m, s) = (0.5 * (l + r), 0.5 * (r - l));
                (m * m + s * s).sqrt()
            })
            .fold(0.0f32, f32::max);
        if peak < 3e-5 {
            return;
        }
        let target = 0.85 * radius / peak;
        let k = 1.0 - (-dt / 0.4).exp();
        self.gain = if self.gain.is_finite() && self.gain > 0.0 && self.gain < 4.0 * target {
            self.gain + (target - self.gain) * k
        } else {
            target
        };
        let points: Vec<Pos2> = self
            .samples
            .iter()
            .map(|&[l, r]| {
                let (m, s) = (0.5 * (l + r), 0.5 * (r - l));
                let v = vec2(s, -m) * self.gain;
                let len = v.length();
                // Keep everything inside the frame.
                c + if len > radius { v * (radius / len) } else { v }
            })
            .collect();
        // Older samples fade out: draw in chunks of increasing opacity.
        const CHUNKS: usize = 8;
        let n = points.len();
        for k in 0..CHUNKS {
            let (a, b) = (k * n / CHUNKS, ((k + 1) * n / CHUNKS + 1).min(n));
            if b > a + 1 {
                let alpha = 0.12 + 0.88 * ((k + 1) as f32 / CHUNKS as f32).powi(2);
                p.add(Shape::line(
                    points[a..b].to_vec(),
                    Stroke::new(1.5, theme::fade(ACCENT, alpha)),
                ));
            }
        }
    }
}
