//! Device matching: id first, then name, in priority order.

use crate::model::{Device, DeviceRef, same_device_id};

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Walk `refs` in priority order. A ref matches the **id** of a present device; failing that its
/// **name** (a re-paired Bluetooth headset gets a new id); failing that the next ref is tried.
/// Nothing left => `None`.
pub fn resolve<'a>(refs: &[DeviceRef], devices: &'a [Device]) -> Option<&'a Device> {
    refs.iter().find_map(|r| {
        devices
            .iter()
            .find(|d| d.present && same_device_id(&d.id, &r.id))
            .or_else(|| {
                devices
                    .iter()
                    .find(|d| d.present && same_name(&d.name, &r.name))
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str, name: &str, present: bool) -> Device {
        Device {
            id: id.into(),
            name: name.into(),
            nickname: None,
            present,
            is_default: false,
        }
    }

    fn r(id: &str, name: &str) -> DeviceRef {
        DeviceRef {
            id: id.into(),
            name: name.into(),
        }
    }

    #[test]
    fn id_beats_name_and_order_is_priority() {
        let devices = [dev("a", "Alpha", true), dev("b", "Beta", true)];
        assert_eq!(resolve(&[r("b", "Alpha")], &devices).unwrap().id, "b");
        assert_eq!(
            resolve(&[r("zz", "Beta"), r("a", "Alpha")], &devices)
                .unwrap()
                .id,
            "b"
        );
    }

    #[test]
    fn absent_devices_never_match() {
        let devices = [dev("a", "Alpha", false)];
        assert!(resolve(&[r("a", "Alpha")], &devices).is_none());
        assert!(resolve(&[], &devices).is_none());
    }

    #[test]
    fn id_match_ignores_case() {
        let devices = [dev("{0.0.0.00000000}.{abc}", "Alpha", true)];
        assert!(resolve(&[r("{0.0.0.00000000}.{ABC}", "Other")], &devices).is_some());
    }

    #[test]
    fn name_match_ignores_case_and_padding() {
        let devices = [dev("new", "Headset (HS80)", true)];
        assert_eq!(
            resolve(&[r("old", " headset (hs80) ")], &devices)
                .unwrap()
                .id,
            "new"
        );
    }
}
