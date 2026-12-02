//! Editor screenshots without a window or GPU: the editor runs headless (`preview::Headless`)
//! with the real engine on the preview test signal, egui tessellates the frame at the requested
//! pixel density, and the triangles are rasterised here on the CPU the way egui's OpenGL
//! renderer draws them (premultiplied colours, blending in gamma space, bilinear texture
//! sampling, egui's own anti-aliasing by feathered edges).

use egui::epaint::{ClippedPrimitive, ImageData, Primitive, TextureId};
use orthogon_plugin::params::OrthogonParams;
use orthogon_plugin::presets::{self, Library, Musical};
use orthogon_plugin::preview::{Headless, Host};
use orthogon_plugin::telemetry;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// An RGBA image with premultiplied components in 0..1 (gamma space).
struct Image {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Image {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![[0.0, 0.0, 0.0, 1.0]; w * h],
        }
    }

    /// Bilinear sample at texture coordinates `(u, v)` in 0..1 (clamped at the edges).
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = (u * self.w as f32 - 0.5).clamp(0.0, (self.w - 1) as f32);
        let y = (v * self.h as f32 - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize| self.px[y * self.w + x];
        let mut out = [0.0; 4];
        for (k, o) in out.iter_mut().enumerate() {
            let top = p(x0, y0)[k] * (1.0 - fx) + p(x1, y0)[k] * fx;
            let bottom = p(x0, y1)[k] * (1.0 - fx) + p(x1, y1)[k] * fx;
            *o = top * (1.0 - fy) + bottom * fy;
        }
        out
    }
}

/// Applies egui's texture updates.
fn update_textures(textures: &mut HashMap<TextureId, Image>, delta: &egui::TexturesDelta) {
    for (id, d) in delta
        .set
        .iter()
        .flat_map(|(id, ds)| ds.iter().map(move |d| (id, d)))
    {
        let ImageData::Color(img) = &d.image;
        let [w, h] = img.size;
        let px: Vec<[f32; 4]> = img
            .pixels
            .iter()
            .map(|c| c.to_array().map(|v| f32::from(v) / 255.0))
            .collect();
        match d.pos {
            None => {
                textures.insert(*id, Image { w, h, px });
            }
            Some([x0, y0]) => {
                let t = textures
                    .get_mut(id)
                    .expect("partial update of a known texture");
                for y in 0..h {
                    for x in 0..w {
                        t.px[(y0 + y) * t.w + x0 + x] = px[y * w + x];
                    }
                }
            }
        }
    }
}

/// Rasterises tessellated primitives into `target` (pixel coordinates = points · ppp).
fn rasterise(
    target: &mut Image,
    prims: &[ClippedPrimitive],
    textures: &HashMap<TextureId, Image>,
    ppp: f32,
) {
    for prim in prims {
        let Primitive::Mesh(mesh) = &prim.primitive else {
            continue;
        };
        let Some(tex) = textures.get(&mesh.texture_id) else {
            continue;
        };
        let clip = prim.clip_rect;
        let cx0 = ((clip.min.x * ppp).round().max(0.0) as usize).min(target.w);
        let cy0 = ((clip.min.y * ppp).round().max(0.0) as usize).min(target.h);
        let cx1 = ((clip.max.x * ppp).round().max(0.0) as usize).min(target.w);
        let cy1 = ((clip.max.y * ppp).round().max(0.0) as usize).min(target.h);
        for tri in mesh.indices.as_chunks::<3>().0 {
            let v = tri.map(|i| &mesh.vertices[i as usize]);
            let p = v.map(|v| [v.pos.x * ppp, v.pos.y * ppp]);
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
            if area.abs() < 1e-12 {
                continue;
            }
            let min_x = p.iter().map(|q| q[0]).fold(f32::INFINITY, f32::min);
            let max_x = p.iter().map(|q| q[0]).fold(f32::NEG_INFINITY, f32::max);
            let min_y = p.iter().map(|q| q[1]).fold(f32::INFINITY, f32::min);
            let max_y = p.iter().map(|q| q[1]).fold(f32::NEG_INFINITY, f32::max);
            let x0 = (min_x.floor().max(cx0 as f32)) as usize;
            let x1 = (max_x.ceil().min(cx1 as f32)) as usize;
            let y0 = (min_y.floor().max(cy0 as f32)) as usize;
            let y1 = (max_y.ceil().min(cy1 as f32)) as usize;
            // Edge functions, oriented so that the inside is positive; a pixel centre exactly on
            // an edge belongs to the triangle only for top-left edges (no double blending).
            let s = area.signum();
            let edge = |a: [f32; 2], b: [f32; 2], q: [f32; 2]| {
                s * ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]))
            };
            let top_left = |a: [f32; 2], b: [f32; 2]| {
                let (dx, dy) = (s * (b[0] - a[0]), s * (b[1] - a[1]));
                (dy == 0.0 && dx > 0.0) || dy < 0.0
            };
            let e = [(1, 2), (2, 0), (0, 1)];
            let tl = e.map(|(a, b)| top_left(p[a], p[b]));
            for y in y0..y1 {
                for x in x0..x1 {
                    let q = [x as f32 + 0.5, y as f32 + 0.5];
                    let w = e.map(|(a, b)| edge(p[a], p[b], q));
                    if (0..3).any(|k| w[k] < 0.0 || (w[k] == 0.0 && !tl[k])) {
                        continue;
                    }
                    let sum = w[0] + w[1] + w[2];
                    let b = w.map(|wk| wk / sum);
                    let u = b[0] * v[0].uv.x + b[1] * v[1].uv.x + b[2] * v[2].uv.x;
                    let t = b[0] * v[0].uv.y + b[1] * v[1].uv.y + b[2] * v[2].uv.y;
                    let texel = tex.sample(u, t);
                    let mut src = [0.0f32; 4];
                    for k in 0..4 {
                        let c = b[0] * f32::from(v[0].color.to_array()[k])
                            + b[1] * f32::from(v[1].color.to_array()[k])
                            + b[2] * f32::from(v[2].color.to_array()[k]);
                        src[k] = c / 255.0 * texel[k];
                    }
                    let d = &mut target.px[y * target.w + x];
                    for k in 0..4 {
                        d[k] = src[k] + d[k] * (1.0 - src[3]);
                    }
                }
            }
        }
    }
}

fn write_png(path: &Path, img: &Image) {
    let file = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img.w as u32, img.h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().expect("png header");
    let data: Vec<u8> = img
        .px
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8))
        .collect();
    writer.write_image_data(&data).expect("png data");
}

/// One screenshot configuration.
struct Shot {
    name: &'static str,
    scale: f32,
    advanced: bool,
    preset_list: bool,
    /// The Mono audition kept on.
    mono: bool,
    /// The pointer over the Level anchor, leaning 40 % towards mono.
    anchor_hover: bool,
}

/// Renders the editor screenshots into `dir`.
pub fn run(dir: &Path) {
    std::fs::create_dir_all(dir).expect("create output directory");
    // Sample user presets in a temporary folder (the real per-user folder is not touched).
    let library_dir = std::env::temp_dir().join("orthogon-screenshot-presets");
    let _ = std::fs::remove_dir_all(&library_dir);
    let library = Library::new(&library_dir);
    let wide = Musical {
        width: 90.0,
        level_anchor: 0.75,
        ..Musical::default()
    };
    library
        .save("My kick-safe sub", &presets::factory()[1].values)
        .expect("sample preset");
    library.save("Wide 808", &wide).expect("sample preset");
    let shots = [
        Shot {
            name: "editor-100",
            scale: 1.0,
            advanced: false,
            preset_list: false,
            mono: false,
            anchor_hover: false,
        },
        Shot {
            name: "editor-200",
            scale: 2.0,
            advanced: false,
            preset_list: false,
            mono: false,
            anchor_hover: false,
        },
        Shot {
            name: "editor-advanced-100",
            scale: 1.0,
            advanced: true,
            preset_list: false,
            mono: false,
            anchor_hover: false,
        },
        Shot {
            name: "editor-presets-100",
            scale: 1.0,
            advanced: false,
            preset_list: true,
            mono: false,
            anchor_hover: false,
        },
        Shot {
            name: "editor-mono-100",
            scale: 1.0,
            advanced: false,
            preset_list: false,
            mono: true,
            anchor_hover: false,
        },
        Shot {
            name: "editor-anchor-hover-100",
            scale: 1.0,
            advanced: false,
            preset_list: false,
            mono: false,
            anchor_hover: true,
        },
    ];
    for shot in shots {
        let params = Arc::new(OrthogonParams::default());
        params.ui_scale.store(
            (shot.scale * 100.0).round() as u32,
            std::sync::atomic::Ordering::Relaxed,
        );
        let (tap, feed) = telemetry::channel();
        let mut host = Host::new(params.clone(), tap, 48_000.0);
        let mut ui = Headless::new(params.clone(), feed);
        ui.state_mut().set_library(library.clone());
        if shot.advanced {
            ui.state_mut().toggle_advanced();
        }
        if shot.preset_list {
            ui.state_mut().open_preset_list();
        }
        if shot.mono {
            ui.state_mut().latch_mono_audition(true);
        }
        // Pointer input for the Level anchor shot: drag the handle from the centre to 40 %
        // towards mono, release, and stay over it.
        let anchor_events = |k: usize| {
            let at = |x: f32| egui::pos2(x, 348.0);
            let button = |x: f32, pressed: bool| egui::Event::PointerButton {
                pos: at(x),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            match k {
                0 => vec![egui::Event::PointerMoved(at(273.0))],
                1 => vec![button(273.0, true)],
                2 => vec![egui::Event::PointerMoved(at(231.0))],
                3 => vec![button(231.0, false)],
                _ => vec![egui::Event::PointerMoved(at(231.0))],
            }
        };
        // One frame first, so the audio side runs with the editor's audition from the start
        // (its texture uploads are kept: later frames only update parts of the font atlas).
        let mut textures = HashMap::new();
        let (first, _) = ui.frame(shot.scale, 1.0 / 60.0, Vec::new());
        update_textures(&mut textures, &first.textures_delta);
        host.run_offline(1.5);
        let mut last = None;
        // About 0.7 s of frames at 60 Hz, so the meters and the scope gain settle.
        for k in 0..42 {
            host.run_offline(1.0 / 60.0);
            let events = if shot.anchor_hover {
                anchor_events(k)
            } else {
                Vec::new()
            };
            let (out, _) = ui.frame(shot.scale, 1.0 / 60.0, events);
            update_textures(&mut textures, &out.textures_delta);
            last = Some(out);
        }
        let out = last.expect("a frame");
        let prims = ui.context().tessellate(out.shapes, out.pixels_per_point);
        let ppp = out.pixels_per_point;
        let (w, h) = (
            (orthogon_plugin::editor::WIDTH * ppp).round() as usize,
            (orthogon_plugin::editor::HEIGHT * ppp).round() as usize,
        );
        let mut img = Image::new(w, h);
        rasterise(&mut img, &prims, &textures, ppp);
        let path = dir.join(format!("{}.png", shot.name));
        write_png(&path, &img);
        println!("wrote {} ({w} x {h})", path.display());
    }
    let _ = std::fs::remove_dir_all(&library_dir);
}
