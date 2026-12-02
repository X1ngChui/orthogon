//! Opens the Orthogon editor in a window without a host. The real engine runs in real time on a
//! mono test bass line (48 kHz), so the scope, meters and read-outs move; every control acts on
//! the engine as in a host.
//!
//! ```sh
//! cargo run --release -p orthogon-plugin --example preview            # 100 %
//! cargo run --release -p orthogon-plugin --example preview -- --scale 200
//! ```

use nice_plug::editor::{Editor, EditorHandle, SpawnedEditor};
use orthogon_plugin::params::OrthogonParams;
use orthogon_plugin::{editor, preview, telemetry};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scale = args
        .iter()
        .position(|a| a == "--scale")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(100);

    let params = Arc::new(OrthogonParams::default());
    params.ui_scale.store(scale, Ordering::Relaxed);
    let (tap, feed) = telemetry::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let audio = preview::Host::new(params.clone(), tap, 48_000.0).spawn_realtime(stop.clone());

    let editor = editor::create(params, feed).expect("editor");
    // Safety: this is a standalone process that owns its windows.
    unsafe { editor.assume_standalone_in_process() };
    let SpawnedEditor { handle, window } = editor
        .spawn(None, false, None, preview::gui_context(), None)
        .expect("open the editor window");
    let result = <<nice_plug_egui::EguiEditor<editor::OrthogonEditor> as Editor>::Handle as EditorHandle>::run_until_closed(window);
    drop(handle);
    stop.store(true, Ordering::Relaxed);
    audio.join().expect("audio thread");
    if let Err(e) = result {
        eprintln!("window error: {e}");
    }
}
