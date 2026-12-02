//! Output meters (left, right and the mono fold-down) and the correlation bar.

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

/// Correlation bar from −1 to +1: the measured value as a bar from 0, the theoretical `cos θ`
/// as a tick.
pub fn correlation_bar(ui: &Ui, rect: Rect, measured: Option<f32>, theory: f32) {
    let p = ui.painter();
    p.rect_filled(rect, 3.0, TRACK);
    let x_of = |c: f32| rect.left() + (c.clamp(-1.0, 1.0) + 1.0) / 2.0 * rect.width();
    let x0 = x_of(0.0);
    if let Some(m) = measured {
        let xm = x_of(m);
        let fill = Rect::from_x_y_ranges(x0.min(xm)..=x0.max(xm), rect.y_range());
        p.rect_filled(fill, 2.0, if m < 0.0 { RED } else { ACCENT });
    }
    let xc = p.round_to_pixel_center(x0);
    p.vline(xc, rect.y_range(), Stroke::new(1.0, theme::fade(TEXT, 0.3)));
    // Theoretical value: a small triangle above the bar.
    let xt = x_of(theory);
    let tip = pos2(xt, rect.top() - 1.0);
    p.add(egui::Shape::convex_polygon(
        vec![tip, tip + vec2(-4.0, -6.0), tip + vec2(4.0, -6.0)],
        TEXT,
        Stroke::NONE,
    ));
    for (c, t) in [(-1.0, "\u{2212}1"), (0.0, "0"), (1.0, "+1")] {
        p.text(
            pos2(x_of(c), rect.bottom() + 4.0),
            Align2::CENTER_TOP,
            t,
            theme::font(8.5),
            TEXT_FAINT,
        );
    }
}
