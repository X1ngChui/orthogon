//! Parameter IDs are frozen from the first release on: hosts store them in projects and
//! automation, so a released ID must never be renamed or reused (decision D52). The lists are
//! append-only; a failure here means an ID changed. The numeric VST3/CLAP IDs derived from these
//! strings are checked through the CLAP entry point in `clap_host.rs`.

use nice_plug::prelude::*;
use orthogon_plugin::params::OrthogonParams;

/// (string ID, kind) of the parameters. Append only.
const FROZEN: &[(&str, &str)] = &[
    ("width", "float"),
    ("level_anchor", "float"),
    ("phase_rotation", "float"),
    ("swap_sides", "bool"),
    ("keep_stereo", "bool"),
    ("output_gain", "float"),
    ("low_reach", "float"),
    ("bypass", "bool"),
];

/// Persisted (non-parameter) fields. Append only.
const FROZEN_FIELDS: &[&str] = &["state_version", "ui_scale", "preset"];

fn kind(p: &ParamPtr) -> &'static str {
    match p {
        ParamPtr::FloatParam(_) => "float",
        ParamPtr::IntParam(_) => "int",
        ParamPtr::BoolParam(_) => "bool",
        ParamPtr::EnumParam(_) => "enum",
    }
}

#[test]
fn parameter_ids_are_frozen() {
    let params = OrthogonParams::default();
    let mut current: Vec<(String, &'static str)> = params
        .param_map()
        .iter()
        .map(|(id, ptr, _)| (id.clone(), kind(ptr)))
        .collect();
    current.sort();
    let mut frozen: Vec<(String, &'static str)> =
        FROZEN.iter().map(|&(id, k)| (id.to_string(), k)).collect();
    frozen.sort();
    assert_eq!(current, frozen, "parameter IDs or kinds changed");
}

#[test]
fn persisted_field_keys_are_frozen() {
    let params = OrthogonParams::default();
    let fields = params.serialize_fields();
    // The saved state lists the keys sorted; the frozen list is in order of addition.
    let keys: Vec<&str> = fields.keys().map(String::as_str).collect();
    let mut frozen = FROZEN_FIELDS.to_vec();
    frozen.sort_unstable();
    assert_eq!(keys, frozen);
}
