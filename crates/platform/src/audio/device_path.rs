// Prefix/suffix scheme per Windows' AudioPolicyConfig factory, as used by EarTrumpet and
// ppolkadot/glass-mixer @045a590 (MIT) `src/audio/app_routing.rs`. Only render is used.
//! Wrapping of an MMDevice id into the device-interface path the factory expects, and back.

const MMDEVAPI_PREFIX: &str = r"\\?\SWD#MMDEVAPI#";
const RENDER_INTERFACE: &str = "#{e6327cad-dcec-4949-ae8a-991e976a79d2}";
const CAPTURE_INTERFACE: &str = "#{2eef81be-33fa-4800-9670-1cd474972c3f}";

/// `\\?\SWD#MMDEVAPI#<id>#{e6327cad-...}` for a render endpoint.
pub fn pack_render(id: &str) -> String {
    format!("{MMDEVAPI_PREFIX}{id}{RENDER_INTERFACE}")
}

/// The endpoint id inside a device-interface path; `None` for an empty value. A bare id passes
/// through unchanged.
pub fn unpack(path: &str) -> Option<String> {
    let id = path.strip_prefix(MMDEVAPI_PREFIX).unwrap_or(path);
    let id = id
        .strip_suffix(RENDER_INTERFACE)
        .or_else(|| id.strip_suffix(CAPTURE_INTERFACE))
        .unwrap_or(id);
    (!id.trim().is_empty()).then(|| id.to_owned())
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
}
