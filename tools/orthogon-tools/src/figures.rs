//! Figure data export (filled in as the design document grows).

pub fn run(out: &std::path::Path) {
    std::fs::create_dir_all(out).expect("create output directory");
}
