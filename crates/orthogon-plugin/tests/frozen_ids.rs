//! Parameter IDs are frozen: hosts store them in projects and automation, so a released ID must
//! never be renamed or reused. The lists are append-only; a failure here means an ID changed.
//! Removed parameters and enum variants move to the reserved lists and stay there forever. The
//! numeric VST3/CLAP IDs derived from these strings are checked through the CLAP entry point in
//! `clap_host.rs`.

use nice_plug::prelude::*;
use orthogon_plugin::params::{
    MonitorChoice, OrientationChoice, OrthogonParams, RESERVED_IDS, SourceChoice, ToleranceChoice,
};

/// (string ID, kind) of the current parameters. Append only.
const FROZEN: &[(&str, &str)] = &[
    ("width", "float"),
    ("level_law", "float"),
    ("mono_phase", "float"),
    ("orientation", "enum"),
    ("keep_side", "bool"),
    ("output_gain", "float"),
    ("fir_edge", "float"),
    ("fir_tolerance", "enum"),
    ("source", "enum"),
    ("monitor", "enum"),
    ("bypass", "bool"),
];

/// IDs of removed parameters (zero-latency engine D46, focus band D47). Never reused.
const RESERVED: &[&str] = &[
    "engine",
    "iir_edge",
    "iir_auto_order",
    "iir_order",
    "focus",
    "focus_low_on",
    "focus_low",
    "focus_high_on",
    "focus_high",
    "focus_slope",
];

/// (parameter, current variant IDs, frozen variant IDs).
type Variants = (
    &'static str,
    Option<&'static [&'static str]>,
    &'static [&'static str],
);

/// Enum variant IDs, in order. Append only (new variants go at the end).
fn frozen_variants() -> Vec<Variants> {
    vec![
        (
            "orientation",
            OrientationChoice::ids(),
            &["left-leads", "right-leads"],
        ),
        (
            "fir_tolerance",
            ToleranceChoice::ids(),
            &["1db", "0.5db", "0.1db", "0.01db"],
        ),
        ("source", SourceChoice::ids(), &["mid", "left", "right"]),
        ("monitor", MonitorChoice::ids(), &["stereo", "mono", "side"]),
    ]
}

/// Removed enum variant IDs: (parameter, variant). Never reused.
const RESERVED_VARIANTS: &[(&str, &str)] = &[("monitor", "reference")];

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
fn removed_ids_stay_reserved() {
    assert_eq!(RESERVED_IDS.as_slice(), RESERVED, "reserved list changed");
    for id in RESERVED {
        assert!(
            FROZEN.iter().all(|&(f, _)| f != *id),
            "reserved ID {id} reused"
        );
    }
    for (param, variant) in RESERVED_VARIANTS {
        for (p, ids, _) in frozen_variants() {
            if p == *param {
                assert!(
                    !ids.unwrap_or_default().contains(variant),
                    "reserved variant {variant} of {param} reused"
                );
            }
        }
    }
}

#[test]
fn enum_variant_ids_are_frozen() {
    for (param, ids, frozen) in frozen_variants() {
        assert_eq!(ids, Some(frozen), "variant IDs of `{param}` changed");
    }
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
