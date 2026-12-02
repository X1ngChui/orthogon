//! Presets (decision D42).
//!
//! A preset holds the musical settings only: width, mono/stereo priority, phase rotation, swap
//! sides, keep original stereo, output, the focus band and the source. It never holds the
//! engine (phase-exact mode), its precision, the accuracy edge, the monitor mode (including
//! Phase match), bypass or the editor size, so loading a preset never changes the latency or a
//! track's role.
//!
//! Factory presets are built in and read-only. User presets are human-readable JSON files with
//! a format version, one per preset, in `Documents\Zinc\Orthogon\Presets`; the file name is the
//! preset name. Presets are read, written and applied by the editor (GUI thread), through the
//! host like any other parameter change; nothing here runs on the audio thread.
//!
//! File format (keys and enum values are the frozen parameter and variant IDs):
//!
//! ```json
//! {
//!   "format": "orthogon-preset",
//!   "version": 1,
//!   "name": "Club sub",
//!   "params": { "width": 80.0, "level_law": 0.0, "focus": true, "focus_slope": "24db", … }
//! }
//! ```
//!
//! A missing parameter takes its default value and an unknown one is ignored, so presets from
//! older and newer releases load.

use crate::params::{OrientationChoice, OrthogonParams, SlopeChoice, SourceChoice};
use nice_plug::prelude::{Enum, Param, ParamSetter};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// Name of the factory preset that matches the parameter defaults.
pub const DEFAULT_NAME: &str = "Default";
/// Value of the `format` key.
pub const FORMAT: &str = "orthogon-preset";
/// Current preset format version.
pub const FORMAT_VERSION: u32 = 1;
/// File extension of user presets.
pub const EXTENSION: &str = "json";

/// The musical settings a preset holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Musical {
    /// Width in percent.
    pub width: f32,
    /// Level law λ (mono/stereo priority).
    pub level_law: f32,
    /// Phase rotation in degrees.
    pub mono_phase: f32,
    /// Swap sides (right leads).
    pub swap_sides: bool,
    /// Keep original stereo.
    pub keep_side: bool,
    /// Output gain in dB.
    pub output_gain: f32,
    /// Focus on.
    pub focus: bool,
    /// Focus low edge on.
    pub focus_low_on: bool,
    /// Focus low edge in Hz.
    pub focus_low: f32,
    /// Focus high edge on.
    pub focus_high_on: bool,
    /// Focus high edge in Hz.
    pub focus_high: f32,
    /// Focus slope.
    pub focus_slope: SlopeChoice,
    /// Source.
    pub source: SourceChoice,
}

impl Default for Musical {
    /// The parameter defaults (a test checks that they agree).
    fn default() -> Self {
        Self {
            width: 100.0,
            level_law: 0.5,
            mono_phase: 0.0,
            swap_sides: false,
            keep_side: true,
            output_gain: 0.0,
            focus: false,
            focus_low_on: true,
            focus_low: 30.0,
            focus_high_on: true,
            focus_high: 250.0,
            focus_slope: SlopeChoice::Db24,
            source: SourceChoice::Mid,
        }
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-3 * (1.0 + a.abs().max(b.abs()))
}

fn enum_id<T: Enum>(v: T) -> &'static str {
    T::ids().map_or("", |ids| ids[v.to_index()])
}

fn enum_from_id<T: Enum>(id: &str) -> Option<T> {
    T::ids()?.iter().position(|i| *i == id).map(T::from_index)
}

impl Musical {
    /// The current values of `params`.
    pub fn capture(params: &OrthogonParams) -> Self {
        Self {
            width: params.width.value(),
            level_law: params.level_law.value(),
            mono_phase: params.mono_phase.value(),
            swap_sides: params.orientation.value() == OrientationChoice::RightLeads,
            keep_side: params.keep_side.value(),
            output_gain: params.output_gain.value(),
            focus: params.focus.value(),
            focus_low_on: params.focus_low_on.value(),
            focus_low: params.focus_low.value(),
            focus_high_on: params.focus_high_on.value(),
            focus_high: params.focus_high.value(),
            focus_slope: params.focus_slope.value(),
            source: params.source.value(),
        }
    }

    /// Whether two sets of settings are the same (floats within the parameters' step sizes).
    pub fn matches(&self, other: &Self) -> bool {
        close(self.width, other.width)
            && close(self.level_law, other.level_law)
            && close(self.mono_phase, other.mono_phase)
            && self.swap_sides == other.swap_sides
            && self.keep_side == other.keep_side
            && close(self.output_gain, other.output_gain)
            && self.focus == other.focus
            && self.focus_low_on == other.focus_low_on
            && close(self.focus_low, other.focus_low)
            && self.focus_high_on == other.focus_high_on
            && close(self.focus_high, other.focus_high)
            && self.focus_slope == other.focus_slope
            && self.source == other.source
    }

    /// Sets the parameters that differ, each as one host gesture. GUI thread only.
    pub fn apply(&self, params: &OrthogonParams, setter: &ParamSetter<'_>) {
        fn set<P: Param>(setter: &ParamSetter<'_>, p: &P, v: P::Plain)
        where
            P::Plain: PartialEq,
        {
            if p.unmodulated_plain_value() != v {
                setter.begin_set_parameter(p);
                setter.set_parameter(p, v);
                setter.end_set_parameter(p);
            }
        }
        set(setter, &params.width, self.width);
        set(setter, &params.level_law, self.level_law);
        set(setter, &params.mono_phase, self.mono_phase);
        set(
            setter,
            &params.orientation,
            if self.swap_sides {
                OrientationChoice::RightLeads
            } else {
                OrientationChoice::LeftLeads
            },
        );
        set(setter, &params.keep_side, self.keep_side);
        set(setter, &params.output_gain, self.output_gain);
        set(setter, &params.focus_low_on, self.focus_low_on);
        set(setter, &params.focus_low, self.focus_low);
        set(setter, &params.focus_high_on, self.focus_high_on);
        set(setter, &params.focus_high, self.focus_high);
        set(setter, &params.focus_slope, self.focus_slope);
        set(setter, &params.source, self.source);
        set(setter, &params.focus, self.focus);
    }

    /// The preset file contents (pretty-printed JSON).
    pub fn to_json(&self, name: &str) -> String {
        let v = json!({
            "format": FORMAT,
            "version": FORMAT_VERSION,
            "name": name,
            "params": {
                "width": self.width,
                "level_law": self.level_law,
                "mono_phase": self.mono_phase,
                "orientation": enum_id(if self.swap_sides {
                    OrientationChoice::RightLeads
                } else {
                    OrientationChoice::LeftLeads
                }),
                "keep_side": self.keep_side,
                "output_gain": self.output_gain,
                "focus": self.focus,
                "focus_low_on": self.focus_low_on,
                "focus_low": self.focus_low,
                "focus_high_on": self.focus_high_on,
                "focus_high": self.focus_high,
                "focus_slope": enum_id(self.focus_slope),
                "source": enum_id(self.source),
            }
        });
        serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"
    }

    /// Reads preset file contents. Missing or invalid values take their defaults; unknown keys
    /// are ignored.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON ({e})"))?;
        if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err("not an Orthogon preset".into());
        }
        let empty = Map::new();
        let p = v.get("params").and_then(Value::as_object).unwrap_or(&empty);
        let d = Self::default();
        let num = |k: &str, def: f32| p.get(k).and_then(Value::as_f64).map_or(def, |x| x as f32);
        let flag = |k: &str, def: bool| p.get(k).and_then(Value::as_bool).unwrap_or(def);
        let id = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("");
        Ok(Self {
            width: num("width", d.width).clamp(0.0, 100.0),
            level_law: num("level_law", d.level_law).clamp(0.0, 1.0),
            mono_phase: num("mono_phase", d.mono_phase).clamp(-180.0, 180.0),
            swap_sides: enum_from_id::<OrientationChoice>(id("orientation"))
                .map_or(d.swap_sides, |o| o == OrientationChoice::RightLeads),
            keep_side: flag("keep_side", d.keep_side),
            output_gain: num("output_gain", d.output_gain).clamp(-24.0, 12.0),
            focus: flag("focus", d.focus),
            focus_low_on: flag("focus_low_on", d.focus_low_on),
            focus_low: num("focus_low", d.focus_low).clamp(15.0, 200.0),
            focus_high_on: flag("focus_high_on", d.focus_high_on),
            focus_high: num("focus_high", d.focus_high).clamp(60.0, 2000.0),
            focus_slope: enum_from_id(id("focus_slope")).unwrap_or(d.focus_slope),
            source: enum_from_id(id("source")).unwrap_or(d.source),
        })
    }
}

/// A named preset.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    /// Display name (for user presets, the file name without extension).
    pub name: String,
    /// Built in and read-only.
    pub factory: bool,
    /// The settings.
    pub values: Musical,
}

/// The factory presets, in browser order.
pub fn factory() -> Vec<Preset> {
    let d = Musical::default();
    let band = |low: f32, high: f32, slope| Musical {
        focus: true,
        focus_low_on: true,
        focus_low: low,
        focus_high_on: true,
        focus_high: high,
        focus_slope: slope,
        ..d
    };
    let list = [
        (DEFAULT_NAME, d),
        (
            "Club sub",
            Musical {
                width: 80.0,
                level_law: 0.0,
                ..band(30.0, 120.0, SlopeChoice::Db24)
            },
        ),
        (
            "Headphones wide",
            Musical {
                level_law: 1.0,
                ..d
            },
        ),
        (
            "Focused sub (40\u{2013}120 Hz)",
            band(40.0, 120.0, SlopeChoice::Db24),
        ),
        (
            "Gentle",
            Musical {
                width: 50.0,
                ..band(30.0, 250.0, SlopeChoice::Db12)
            },
        ),
        ("Upper bass", band(80.0, 250.0, SlopeChoice::Db24)),
        (
            "Classic quadrature",
            Musical {
                level_law: 1.0,
                mono_phase: 45.0,
                ..d
            },
        ),
    ];
    list.into_iter()
        .map(|(name, values)| Preset {
            name: name.to_string(),
            factory: true,
            values,
        })
        .collect()
}

/// Checks a user preset name and returns it trimmed. Names are file names, so the characters
/// Windows does not allow in file names are rejected.
pub fn validate_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter a name.".into());
    }
    if name.chars().count() > 64 {
        return Err("Use at most 64 characters.".into());
    }
    if let Some(c) = name
        .chars()
        .find(|c| c.is_control() || "<>:\"/\\|?*".contains(*c))
    {
        return Err(format!("A name cannot contain \u{201c}{c}\u{201d}."));
    }
    if name.ends_with('.') {
        return Err("A name cannot end with a full stop.".into());
    }
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        return Err("Windows reserves this name.".into());
    }
    Ok(name.to_string())
}

/// The user preset folder.
#[derive(Clone, Debug)]
pub struct Library {
    dir: PathBuf,
}

impl Library {
    /// A library in `dir` (created when the first preset is saved).
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The per-user folder `Documents\Zinc\Orthogon\Presets`.
    pub fn user() -> Option<Self> {
        documents_dir().map(|d| {
            Self::new(
                d.join(crate::brand::VENDOR)
                    .join(crate::brand::PRODUCT)
                    .join("Presets"),
            )
        })
    }

    /// The folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file of the preset `name`. Names come from the user and from saved projects (the
    /// preset in use), so a name that is not a valid preset name, or whose file would lie
    /// outside the folder, is refused: no path outside the preset folder is ever read, written
    /// or deleted.
    fn path(&self, name: &str) -> Result<PathBuf, String> {
        let invalid = || format!("\u{201c}{name}\u{201d} is not a valid preset name.");
        if validate_name(name).ok().as_deref() != Some(name) {
            return Err(invalid());
        }
        let path = self.dir.join(format!("{name}.{EXTENSION}"));
        if path.parent() != Some(self.dir.as_path()) {
            return Err(invalid());
        }
        Ok(path)
    }

    /// All readable presets in the folder, sorted by name (case-insensitive). Files that are
    /// not Orthogon presets are skipped.
    pub fn list(&self) -> Vec<Preset> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut presets: Vec<Preset> = entries
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                if path.extension()?.to_str()? != EXTENSION {
                    return None;
                }
                let name = path.file_stem()?.to_str()?.to_string();
                let text = std::fs::read_to_string(&path).ok()?;
                let values = Musical::from_json(&text).ok()?;
                Some(Preset {
                    name,
                    factory: false,
                    values,
                })
            })
            .collect();
        presets.sort_by_key(|p| p.name.to_lowercase());
        presets
    }

    /// Whether a user preset with this name exists.
    pub fn exists(&self, name: &str) -> bool {
        self.path(name).is_ok_and(|p| p.is_file())
    }

    /// Writes (or overwrites) the preset `name`.
    pub fn save(&self, name: &str, values: &Musical) -> Result<(), String> {
        let name = validate_name(name)?;
        let path = self.path(&name)?;
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| format!("Could not create the preset folder ({e})."))?;
        let tmp = self.dir.join(format!("{name}.{EXTENSION}.tmp"));
        std::fs::write(&tmp, values.to_json(&name))
            .map_err(|e| format!("Could not save the preset ({e})."))?;
        std::fs::rename(&tmp, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("Could not save the preset ({e}).")
        })
    }

    /// Renames the preset `old` to `new` (which must not exist yet).
    pub fn rename(&self, old: &str, new: &str) -> Result<(), String> {
        let old_path = self.path(old)?;
        let new = validate_name(new)?;
        if new == old {
            return Ok(());
        }
        if self.exists(&new) && !new.eq_ignore_ascii_case(old) {
            return Err(format!(
                "A preset named \u{201c}{new}\u{201d} already exists."
            ));
        }
        let text = std::fs::read_to_string(&old_path)
            .map_err(|e| format!("Could not read the preset ({e})."))?;
        let values = Musical::from_json(&text)?;
        std::fs::remove_file(&old_path)
            .map_err(|e| format!("Could not rename the preset ({e})."))?;
        self.save(&new, &values)
    }

    /// Deletes the preset `name`.
    pub fn delete(&self, name: &str) -> Result<(), String> {
        std::fs::remove_file(self.path(name)?)
            .map_err(|e| format!("Could not delete the preset ({e})."))
    }
}

/// The user's Documents folder (wherever it was moved, e.g. to OneDrive).
#[cfg(windows)]
fn documents_dir() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};
    let mut path: windows_sys::core::PWSTR = std::ptr::null_mut();
    // Safety: valid pointers; the returned string is freed with CoTaskMemFree as documented
    // (also on failure, where it is null).
    unsafe {
        let hr = SHGetKnownFolderPath(&FOLDERID_Documents, 0, std::ptr::null_mut(), &mut path);
        let result = (hr >= 0 && !path.is_null()).then(|| {
            let len = (0..).take_while(|&i| *path.add(i) != 0).count();
            PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(
                path, len,
            )))
        });
        CoTaskMemFree(path as *const _);
        result
    }
}

/// The user's Documents folder (non-Windows builds, for development only).
#[cfg(not(windows))]
fn documents_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_library(tag: &str) -> Library {
        let dir =
            std::env::temp_dir().join(format!("orthogon-presets-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Library::new(dir)
    }

    #[test]
    fn defaults_agree_with_the_parameters() {
        let params = OrthogonParams::default();
        assert_eq!(Musical::capture(&params), Musical::default());
        assert_eq!(factory()[0].name, DEFAULT_NAME);
        assert_eq!(factory()[0].values, Musical::default());
    }

    #[test]
    fn factory_presets_round_trip_through_json() {
        for p in factory() {
            let text = p.values.to_json(&p.name);
            assert_eq!(Musical::from_json(&text), Ok(p.values), "{}", p.name);
            // Focus edges satisfy the design rule fH ≥ 2 fL (decision D2).
            if p.values.focus {
                assert!(
                    p.values.focus_high >= 2.0 * p.values.focus_low,
                    "{}",
                    p.name
                );
            }
        }
    }

    #[test]
    fn missing_and_unknown_keys() {
        let text = r#"{"format":"orthogon-preset","version":7,"name":"x",
            "params":{"width":42.0,"future":1,"source":"nonsense"}}"#;
        let m = Musical::from_json(text).unwrap();
        assert_eq!(m.width, 42.0);
        assert_eq!(m.source, SourceChoice::Mid);
        assert_eq!(m.level_law, 0.5);
        assert!(Musical::from_json(r#"{"format":"other"}"#).is_err());
        assert!(Musical::from_json("not json").is_err());
    }

    #[test]
    fn names_from_saved_projects_cannot_leave_the_folder() {
        let lib = temp_library("traversal");
        lib.save("inside", &Musical::default()).unwrap();
        // A preset file next to the folder, where a crafted name would point.
        let outside = lib.dir().parent().unwrap().join("outside.json");
        std::fs::write(&outside, Musical::default().to_json("outside")).unwrap();
        let bad = [
            "../outside",
            r"..\outside",
            r"C:\outside",
            "/outside",
            " inside",
            "inside ",
            "..",
        ];
        for name in bad {
            assert!(!lib.exists(name), "{name:?}");
            assert!(lib.delete(name).is_err(), "{name:?}");
            assert!(lib.rename(name, "renamed").is_err(), "{name:?}");
        }
        for name in &bad[..4] {
            assert!(lib.rename("inside", name).is_err(), "{name:?}");
            assert!(lib.save(name, &Musical::default()).is_err(), "{name:?}");
        }
        assert!(outside.is_file(), "a file outside the folder was touched");
        assert!(lib.exists("inside"));
        std::fs::remove_file(outside).unwrap();
        std::fs::remove_dir_all(lib.dir()).unwrap();
    }

    #[test]
    fn documents_folder_is_found() {
        let d = documents_dir().expect("documents folder");
        assert!(d.is_absolute(), "{d:?}");
    }

    #[test]
    fn names_are_checked() {
        assert_eq!(validate_name("  Wide 808 "), Ok("Wide 808".into()));
        for bad in ["", "a/b", "a:b", "CON", "com1", "x.", "a\u{7}b"] {
            assert!(validate_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn library_save_list_rename_delete() {
        let lib = temp_library("ops");
        assert!(lib.list().is_empty());
        let m = Musical {
            width: 66.0,
            ..Musical::default()
        };
        lib.save("Wide 808", &m).unwrap();
        lib.save("another", &Musical::default()).unwrap();
        let names: Vec<_> = lib.list().into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["another", "Wide 808"]);
        assert_eq!(lib.list()[1].values, m);

        lib.rename("Wide 808", "Wider 808").unwrap();
        assert!(!lib.exists("Wide 808") && lib.exists("Wider 808"));
        assert!(lib.rename("Wider 808", "another").is_err());

        lib.delete("another").unwrap();
        assert_eq!(lib.list().len(), 1);
        // Not a preset: skipped.
        std::fs::write(lib.dir().join("readme.json"), "{}").unwrap();
        assert_eq!(lib.list().len(), 1);
        std::fs::remove_dir_all(lib.dir()).unwrap();
    }
}
