//! Saved-state versioning and migration.
//!
//! Every saved state carries the integer [`STATE_VERSION`] in the persisted field
//! [`VERSION_KEY`]. When a project is loaded, [`migrate`] runs before any value is applied
//! (nice-plug calls it through `Plugin::filter_state`): it upgrades the state one version at a
//! time through [`MIGRATIONS`], so a project saved by any earlier release loads in any later one.
//!
//! Rules for future changes:
//! * Never rename or reuse a parameter ID or an enum variant ID (`tests/frozen_ids.rs`).
//! * A change that alters what a saved value means (a new range or mapping, a new parameter
//!   whose default would change the sound of old projects, a different algorithm) increments
//!   [`STATE_VERSION`] and appends one migration that rewrites the old values so that old
//!   projects sound as before.
//! * A state with no version field is treated as version 1, the first released format.
//! * A state from a newer release is loaded as far as it can be (unknown parameters are ignored)
//!   and keeps its version number.

use nice_plug::prelude::PluginState;

/// Current saved-state format version.
///
/// * 1 – first release format, defined by the final parameter set (decision D52; formats of
///   pre-release builds are not supported).
pub const STATE_VERSION: u32 = 1;

/// Key of the version number in [`PluginState::fields`].
pub const VERSION_KEY: &str = "state_version";

/// One upgrade step: rewrites a state of version `v` into version `v + 1`.
pub type Migration = fn(&mut PluginState);

/// `MIGRATIONS[i]` upgrades version `i + 1` to `i + 2`; its length is `STATE_VERSION − 1`.
pub const MIGRATIONS: &[Migration] = &[];

const _: () = assert!(MIGRATIONS.len() == STATE_VERSION as usize - 1);

/// Outcome of a migration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Migrated {
    /// Already at the current version.
    Current,
    /// Upgraded from the given version.
    From(u32),
    /// Written by a newer release (version given); loaded as is.
    Newer(u32),
}

/// Version stored in `state` (1 if absent, which predates versioning).
pub fn saved_version(state: &PluginState) -> u32 {
    state
        .fields
        .get(VERSION_KEY)
        .and_then(|v| serde_json::from_str::<u32>(v).ok())
        .unwrap_or(1)
}

/// Upgrades `state` to [`STATE_VERSION`].
pub fn migrate(state: &mut PluginState) -> Migrated {
    migrate_with(state, MIGRATIONS, STATE_VERSION)
}

/// Upgrades `state` to `current` with the given migration chain (`migrations[i]`: `i + 1` →
/// `i + 2`). Separate from [`migrate`] so the mechanism can be tested with a longer chain.
pub fn migrate_with(state: &mut PluginState, migrations: &[Migration], current: u32) -> Migrated {
    assert_eq!(
        migrations.len() + 1,
        current as usize,
        "one migration per version step"
    );
    let from = saved_version(state).max(1);
    if from > current {
        return Migrated::Newer(from);
    }
    for step in &migrations[(from - 1) as usize..] {
        step(state);
    }
    state
        .fields
        .insert(VERSION_KEY.to_string(), current.to_string());
    if from == current {
        Migrated::Current
    } else {
        Migrated::From(from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nice_plug::plugin::ParamValue;
    use std::collections::BTreeMap;

    fn state(version: Option<u32>, width: f32) -> PluginState {
        let mut fields = BTreeMap::new();
        if let Some(v) = version {
            fields.insert(VERSION_KEY.to_string(), v.to_string());
        }
        let mut params = BTreeMap::new();
        params.insert("width".to_string(), ParamValue::F32(width));
        PluginState {
            version: "0.1.0".into(),
            params,
            fields,
        }
    }

    // A hypothetical future chain: v2 rescales width from 0–100 % to 0–1, v3 renames it.
    fn v1_to_v2(s: &mut PluginState) {
        if let Some(ParamValue::F32(w)) = s.params.get_mut("width") {
            *w /= 100.0;
        }
    }
    fn v2_to_v3(s: &mut PluginState) {
        if let Some(v) = s.params.remove("width") {
            s.params.insert("width_ratio".into(), v);
        }
    }
    const CHAIN: &[Migration] = &[v1_to_v2, v2_to_v3];

    fn width(s: &PluginState, key: &str) -> f32 {
        match s.params.get(key) {
            Some(ParamValue::F32(w)) => *w,
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn chain_runs_every_step_from_the_saved_version() {
        let mut s = state(Some(1), 50.0);
        assert_eq!(migrate_with(&mut s, CHAIN, 3), Migrated::From(1));
        assert_eq!(width(&s, "width_ratio"), 0.5);
        assert_eq!(saved_version(&s), 3);

        let mut s = state(Some(2), 0.25);
        assert_eq!(migrate_with(&mut s, CHAIN, 3), Migrated::From(2));
        assert_eq!(width(&s, "width_ratio"), 0.25);

        let mut s = state(Some(3), 0.75);
        s.params
            .insert("width_ratio".into(), s.params["width"].clone());
        assert_eq!(migrate_with(&mut s, CHAIN, 3), Migrated::Current);
    }

    #[test]
    fn missing_version_is_the_first_format() {
        let mut s = state(None, 40.0);
        assert_eq!(saved_version(&s), 1);
        assert_eq!(migrate_with(&mut s, CHAIN, 3), Migrated::From(1));
        assert_eq!(width(&s, "width_ratio"), 0.4);
    }

    #[test]
    fn newer_state_is_left_alone() {
        let mut s = state(Some(9), 30.0);
        assert_eq!(migrate_with(&mut s, CHAIN, 3), Migrated::Newer(9));
        assert_eq!(width(&s, "width"), 30.0);
        assert_eq!(saved_version(&s), 9);
    }

    #[test]
    fn current_version_round_trip() {
        let mut s = state(Some(STATE_VERSION), 60.0);
        assert_eq!(migrate(&mut s), Migrated::Current);
        assert_eq!(saved_version(&s), STATE_VERSION);
        assert_eq!(s.params.len(), 1, "current states are not rewritten");
        assert_eq!(width(&s, "width"), 60.0);
    }
}
