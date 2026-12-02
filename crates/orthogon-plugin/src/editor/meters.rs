//! Output meters (left, right and the mono fold-down) and the correlation meter.

use super::theme::{self, ACCENT, COOL, RED, TEXT, TEXT_DIM, TEXT_FAINT, TRACK};
use egui::{Align2, Color32, Rect, Stroke, Ui, pos2, vec2};

/// Top and bottom of the meter scale in dBFS.
const DB_TOP: f32 = 6.0;
const DB_BOTTOM: f32 = -48.0;
/// Fall rate of the bars in dB per second.
const FALL_DB_PER_S: f32 = 26.0;
/// How long the numeric peak is held, in seconds.
const HOLD_S: f64 = 1.5;

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// Meter ballistics.
#[derive(Debug)]
pub struct Meters {
    level: [f32; 3],
    hold: [f32; 3],
    hold_until: [f64; 3],
}

impl Default for Meters {
    fn default() -> Self {
        Self {
            level: [-120.0; 3],
            hold: [-120.0; 3],
            hold_until: [0.0; 3],
        }
    }
}

impl Meters {
    /// Takes the peaks since the last frame.
    pub fn update(&mut self, peaks: [f32; 3], now: f64, dt: f32) {
        for k in 0..3 {
            let v = db(peaks[k]);
            self.level[k] = v.max(self.level[k] - FALL_DB_PER_S * dt);
            if v >= self.hold[k] || now > self.hold_until[k] {
                self.hold[k] = v.max(self.level[k]);
                self.hold_until[k] = now + HOLD_S;
            }
        }
    }

    /// Whether the bars are still moving.
    pub fn active(&self) -> bool {
        self.level.iter().any(|&l| l > DB_BOTTOM - 6.0)
    }

    /// Draws three bars (L, R, M) with a dB scale into `rect`.
    pub fn draw(&self, ui: &Ui, rect: Rect) {
        let p = ui.painter();
        let scale_w = 22.0;
        let bars = Rect::from_min_max(rect.min + vec2(scale_w, 18.0), rect.max - vec2(0.0, 18.0));
        let y_of = |d: f32| {
            let t = ((d - DB_BOTTOM) / (DB_TOP - DB_BOTTOM)).clamp(0.0, 1.0);
            bars.bottom() - t * bars.height()
        };
        for d in [6.0, 0.0, -6.0, -12.0, -18.0, -24.0, -36.0, -48.0] {
            let y = p.round_to_pixel_center(y_of(d));
            p.text(
                pos2(rect.left() + scale_w - 6.0, y),
                Align2::RIGHT_CENTER,
                if d > 0.0 {
                    format!("+{d:.0}")
                } else {
                    format!("{d:.0}")
                },
                theme::font(8.5),
                TEXT_FAINT,
            );
        }
        let n = 3.0;
        let gap = 7.0;
        let w = (bars.width() - gap * (n - 1.0)) / n;
        let labels = ["L", "R", "M"];
        let colors: [Color32; 3] = [ACCENT, ACCENT, COOL];
        for k in 0..3 {
            let x0 = bars.left() + k as f32 * (w + gap);
            let track = Rect::from_min_max(pos2(x0, bars.top()), pos2(x0 + w, bars.bottom()));
            p.rect_filled(track, 3.0, TRACK);
            let top = y_of(self.level[k]);
            if self.level[k] > DB_BOTTOM {
                let zero = y_of(0.0);
                let fill = Rect::from_min_max(pos2(x0, top.max(zero)), track.max);
                p.rect_filled(fill, 3.0, theme::fade(colors[k], 0.85));
                if top < zero {
                    let over = Rect::from_min_max(pos2(x0, top), pos2(x0 + w, zero));
                    p.rect_filled(over, 3.0, RED);
                }
            }
            // 0 dB mark.
            let y0 = p.round_to_pixel_center(y_of(0.0));
            p.hline(x0..=x0 + w, y0, Stroke::new(1.0, theme::fade(TEXT, 0.35)));
            p.text(
                pos2(x0 + w / 2.0, bars.bottom() + 5.0),
                Align2::CENTER_TOP,
                labels[k],
                theme::font_medium(9.5),
                if k == 2 { COOL } else { TEXT_DIM },
            );
            let hold = self.hold[k];
            let text = if hold <= -99.5 {
                "\u{2212}\u{221e}".to_string()
            } else {
                format!("{hold:.1}").replace('-', "\u{2212}")
            };
            p.text(
                pos2(x0 + w / 2.0, bars.top() - 5.0),
                Align2::CENTER_BOTTOM,
                text,
                theme::font_medium(8.5),
                if hold > 0.0 { RED } else { TEXT_DIM },
            );
        }
    }
}

/// How long the correlation meter holds its lowest recent value, in seconds.
pub const CORRELATION_HOLD_S: f64 = 2.0;
/// Speed at which the held minimum returns to the current value after the hold, in
/// correlation units per second.
pub const CORRELATION_RETURN_PER_S: f32 = 0.5;

/// Colour of a correlation value: neutral at and above 0, then blending continuously through
/// warm (amber, reached at −0.25) to red at −1. No threshold: a reading of −0.01 looks almost
/// neutral.
pub fn correlation_color(c: f32) -> Color32 {
    fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
        Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
    }
    let neutral = TEXT_DIM;
    if c >= 0.0 {
        neutral
    } else if c > -0.25 {
        mix(neutral, ACCENT, -c / 0.25)
    } else {
        mix(ACCENT, RED, (-c - 0.25) / 0.75)
    }
}

/// Correlation meter: the measured value (integrated over 0.3 s on the audio side, see
/// `telemetry`) as a bar from 0, and a min-hold marker that keeps the lowest recent value for
/// [`CORRELATION_HOLD_S`] and then returns to the current value.
#[derive(Debug, Default)]
pub struct Correlation {
    min: Option<f32>,
    hold_until: f64,
}

impl Correlation {
    /// Takes the current measurement (`None` while the output is silent).
    pub fn update(&mut self, value: Option<f32>, now: f64, dt: f32) {
        let Some(v) = value else {
            self.min = None;
            return;
        };
        match self.min {
            Some(m) if v > m => {
                if now > self.hold_until {
                    self.min = Some((m + CORRELATION_RETURN_PER_S * dt).min(v));
                }
            }
            _ => {
                self.min = Some(v);
                self.hold_until = now + CORRELATION_HOLD_S;
            }
        }
    }

    /// Draws the meter into `rect`.
    pub fn draw(&self, ui: &Ui, rect: Rect, value: Option<f32>) {
        let p = ui.painter();
        p.rect_filled(rect, 3.0, TRACK);
        let x_of = |c: f32| rect.left() + (c.clamp(-1.0, 1.0) + 1.0) / 2.0 * rect.width();
        for (c, a) in [(-0.5, 0.15), (0.5, 0.15)] {
            let x = p.round_to_pixel_center(x_of(c));
            p.vline(x, rect.y_range(), Stroke::new(1.0, theme::fade(TEXT, a)));
        }
        let x0 = x_of(0.0);
        if let Some(v) = value {
            let xv = x_of(v);
            let fill = Rect::from_x_y_ranges(x0.min(xv)..=x0.max(xv), rect.y_range());
            p.rect_filled(fill, 2.0, correlation_color(v));
        }
        if let (Some(m), Some(v)) = (self.min, value)
            && m < v - 0.01
        {
            let xm = x_of(m);
            let marker =
                Rect::from_x_y_ranges(xm - 1.0..=xm + 1.0, rect.top() - 2.0..=rect.bottom() + 2.0);
            p.rect_filled(marker, 1.0, correlation_color(m));
        }
        let xc = p.round_to_pixel_center(x0);
        p.vline(
            xc,
            rect.top() - 3.0..=rect.bottom() + 3.0,
            Stroke::new(1.0, theme::fade(TEXT, 0.45)),
        );
        for (c, t, align) in [
            (-1.0, "\u{2212}1", Align2::RIGHT_CENTER),
            (1.0, "+1", Align2::LEFT_CENTER),
        ] {
            p.text(
                pos2(x_of(c) + 6.0 * c, rect.center().y),
                align,
                t,
                theme::font(9.0),
                TEXT_FAINT,
            );
        }
    }
}
