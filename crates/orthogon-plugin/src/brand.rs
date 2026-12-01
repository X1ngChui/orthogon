//! Vendor and product identity. Every ID and vendor string is derived from [`VENDOR`] and
//! [`PRODUCT`]; only the VST3 class ID is a fixed random value. Values marked *placeholder* are
//! listed in `docs/decisions.md` for the owner's review.

/// Concatenates string constants at compile time, lower-casing the parts flagged `true`.
macro_rules! derived_str {
    ($(($part:expr, $lower:expr)),+ $(,)?) => {{
        const PARTS: &[(&str, bool)] = &[$(($part, $lower)),+];
        const LEN: usize = $crate::brand::total_len(PARTS);
        const BYTES: [u8; LEN] = $crate::brand::join(PARTS);
        match core::str::from_utf8(&BYTES) {
            Ok(s) => s,
            Err(_) => panic!("identity strings must be ASCII"),
        }
    }};
}

/// Vendor name shown by hosts.
pub const VENDOR: &str = "Zinc";
/// Product name shown by hosts and used for the bundle file names.
pub const PRODUCT: &str = "Orthogon";

/// Reverse-domain plug-in ID, `com.<vendor>.<product>` in lower case: `com.zinc.orthogon`. Used
/// as the CLAP ID by the in-process test host (the shipped plug-in is VST3 only).
pub const CLAP_ID: &str = derived_str!(
    ("com.", false),
    (VENDOR, true),
    (".", false),
    (PRODUCT, true)
);

/// Vendor web site. *Placeholder* (the `.invalid` top-level domain never resolves).
pub const URL: &str = derived_str!(
    ("https://", false),
    (VENDOR, true),
    (".invalid/", false),
    (PRODUCT, true)
);

/// Support e-mail address. *Placeholder.*
pub const EMAIL: &str = derived_str!(("support@", false), (VENDOR, true), (".invalid", false));

/// One-line description.
pub const DESCRIPTION: &str = "Mono-safe quadrature stereo widener for sub-bass";

/// VST3 class ID, generated once at random on 2026-12-01 (`AF8DC568-B11C-67A4-E7B8-4125E067B231`).
/// Hosts identify the plug-in by it: it must never change.
pub const VST3_CLASS_ID: [u8; 16] = [
    0xAF, 0x8D, 0xC5, 0x68, 0xB1, 0x1C, 0x67, 0xA4, 0xE7, 0xB8, 0x41, 0x25, 0xE0, 0x67, 0xB2, 0x31,
];

#[doc(hidden)]
pub const fn total_len(parts: &[(&str, bool)]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < parts.len() {
        n += parts[i].0.len();
        i += 1;
    }
    n
}

#[doc(hidden)]
pub const fn join<const N: usize>(parts: &[(&str, bool)]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut k = 0;
    let mut i = 0;
    while i < parts.len() {
        let (text, lower) = parts[i];
        let bytes = text.as_bytes();
        let mut j = 0;
        while j < bytes.len() {
            assert!(bytes[j].is_ascii(), "identity strings must be ASCII");
            out[k] = if lower {
                bytes[j].to_ascii_lowercase()
            } else {
                bytes[j]
            };
            k += 1;
            j += 1;
        }
        i += 1;
    }
    assert!(k == N);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_derived_from_the_vendor_constant() {
        assert_eq!(CLAP_ID, "com.zinc.orthogon");
        assert_eq!(URL, "https://zinc.invalid/orthogon");
        assert_eq!(EMAIL, "support@zinc.invalid");
    }

    /// The VST3 class ID is frozen: changing it orphans every saved project.
    #[test]
    fn vst3_class_id_is_frozen() {
        let hex: String = VST3_CLASS_ID.iter().map(|b| format!("{b:02X}")).collect();
        assert_eq!(hex, "AF8DC568B11C67A4E7B84125E067B231");
    }
}
