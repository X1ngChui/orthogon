//! `bundle`: builds the plug-in in release mode and lays out the Windows VST3 and CLAP bundles.
//!
//! * `<out>/<Product>.vst3/Contents/x86_64-win/<Product>.vst3` (VST3 bundle folder);
//! * `<out>/<Product>.clap` (CLAP plug-in file).
//!
//! Both contain the same DLL, which exports both entry points.

use orthogon_plugin::brand::PRODUCT;
use std::path::Path;
use std::process::Command;

pub fn run(out: &Path) {
    if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        eprintln!("bundle: only x86_64 Windows bundles are laid out by this tool");
        std::process::exit(1);
    }
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let status = Command::new(cargo)
        .args(["build", "--release", "-p", "orthogon-plugin"])
        .status()
        .expect("run cargo");
    assert!(status.success(), "release build failed");

    let dll = Path::new("target/release/orthogon_plugin.dll");
    assert!(dll.is_file(), "{} not found", dll.display());

    let vst3_root = out.join(format!("{PRODUCT}.vst3"));
    if vst3_root.exists() {
        std::fs::remove_dir_all(&vst3_root).expect("remove the old VST3 bundle");
    }
    let vst3_dir = vst3_root.join("Contents").join("x86_64-win");
    std::fs::create_dir_all(&vst3_dir).expect("create the VST3 bundle");
    let vst3 = vst3_dir.join(format!("{PRODUCT}.vst3"));
    std::fs::copy(dll, &vst3).expect("copy the VST3 binary");

    let clap = out.join(format!("{PRODUCT}.clap"));
    std::fs::copy(dll, &clap).expect("copy the CLAP binary");

    println!("VST3: {}", vst3_root.display());
    println!("CLAP: {}", clap.display());
}
