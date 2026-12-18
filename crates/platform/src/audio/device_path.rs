// Prefix/suffix scheme per Windows' AudioPolicyConfig factory, as used by EarTrumpet and
// ppolkadot/glass-mixer @045a590 (MIT) `src/audio/app_routing.rs`. Only render is used.
// Copyright and license text of glass-mixer: see THIRD-PARTY-NOTICES.md at the repo root.
//! Wrapping of an MMDevice id into the device-interface path the factory expects, and back.

use soundlane_core::normalize_device_id;

const MMDEVAPI_PREFIX: &str = r"\\?\SWD#MMDEVAPI#";
const RENDER_INTERFACE: &str = "#{e6327cad-dcec-4949-ae8a-991e976a79d2}";
const CAPTURE_INTERFACE: &str = "#{2eef81be-33fa-4800-9670-1cd474972c3f}";

/// `\\?\SWD#MMDEVAPI#<id>#{e6327cad-...}` for a render endpoint.
pub fn pack_render(id: &str) -> String {
    format!("{MMDEVAPI_PREFIX}{id}{RENDER_INTERFACE}")
}

/// `s` without `prefix`, matched case-insensitively (the path comes back upper-cased).
fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &s[prefix.len()..])
}

fn strip_suffix_ci<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    let at = s.len().checked_sub(suffix.len())?;
    let tail = s.get(at..)?;
    tail.eq_ignore_ascii_case(suffix).then(|| &s[..at])
}

/// The endpoint id inside a device-interface path, in the normalised form (see
/// [`normalize_device_id`]) so it equals what the enumerator reports; `None` for an empty value.
/// A bare id passes through (normalised).
pub fn unpack(path: &str) -> Option<String> {
    let id = strip_prefix_ci(path, MMDEVAPI_PREFIX).unwrap_or(path);
    let id = strip_suffix_ci(id, RENDER_INTERFACE)
        .or_else(|| strip_suffix_ci(id, CAPTURE_INTERFACE))
        .unwrap_or(id);
    let id = normalize_device_id(id);
    (!id.is_empty()).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "{0.0.0.00000000}.{6f1c2b7e-8d4a-4c59-9e3b-5a7d21c0f1a3}";

    #[test]
    fn ids_round_trip_through_the_device_interface_path() {
        let packed = pack_render(ID);
        assert_eq!(
            packed,
            r"\\?\SWD#MMDEVAPI#{0.0.0.00000000}.{6f1c2b7e-8d4a-4c59-9e3b-5a7d21c0f1a3}#{e6327cad-dcec-4949-ae8a-991e976a79d2}"
        );
        assert_eq!(unpack(&packed).as_deref(), Some(ID));
        assert_eq!(unpack(ID).as_deref(), Some(ID));
        assert_eq!(unpack(""), None);
        assert_eq!(unpack("  "), None);
    }

    #[test]
    fn unpack_of_an_upper_case_path_equals_the_enumerator_form() {
        let upper = r"\\?\SWD#MMDEVAPI#{0.0.0.00000000}.{6F1C2B7E-8D4A-4C59-9E3B-5A7D21C0F1A3}#{E6327CAD-DCEC-4949-AE8A-991E976A79D2}";
        assert_eq!(unpack(upper).as_deref(), Some(ID));
        let capture =
            r"\\?\swd#mmdevapi#{0.0.1.00000000}.{AB}#{2EEF81BE-33FA-4800-9670-1CD474972C3F}";
        assert_eq!(unpack(capture).as_deref(), Some("{0.0.1.00000000}.{ab}"));
        // Mixed-case ids still compare equal at the boundary.
        assert!(soundlane_core::same_device_id(
            &unpack(upper).unwrap(),
            "{0.0.0.00000000}.{6F1C2B7E-8D4A-4C59-9E3B-5A7D21C0F1A3}"
        ));
    }
}
