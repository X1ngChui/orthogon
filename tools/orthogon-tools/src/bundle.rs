//! `bundle`: builds the plug-in in release mode and lays out the Windows VST3 bundle
//! `<out>/<Product>.vst3/Contents/x86_64-win/<Product>.vst3`.
//!
//! Orthogon ships as VST3 only (decision D27). The CLAP entry point exists only in test builds
//! (feature `clap-test-host`); the bundler refuses a binary that exports it.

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
    let bytes = std::fs::read(dll).unwrap_or_else(|e| panic!("{}: {e}", dll.display()));
    assert!(
        contains(&bytes, b"GetPluginFactory"),
        "the binary does not export the VST3 entry point"
    );
    assert!(
        !contains(&bytes, b"clap_entry"),
        "the binary exports a CLAP entry point (feature `clap-test-host` must not be enabled)"
    );

    let vst3_root = out.join(format!("{PRODUCT}.vst3"));
    if vst3_root.exists() {
        std::fs::remove_dir_all(&vst3_root).expect("remove the old VST3 bundle");
    }
    let vst3_dir = vst3_root.join("Contents").join("x86_64-win");
    std::fs::create_dir_all(&vst3_dir).expect("create the VST3 bundle");
    std::fs::copy(dll, vst3_dir.join(format!("{PRODUCT}.vst3"))).expect("copy the VST3 binary");

    // A CLAP file left by an earlier version of this tool would be a stale, untested build.
    let stale_clap = out.join(format!("{PRODUCT}.clap"));
    if stale_clap.exists() {
        std::fs::remove_file(&stale_clap).expect("remove the stale CLAP file");
    }

    println!("VST3: {}", vst3_root.display());
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}
