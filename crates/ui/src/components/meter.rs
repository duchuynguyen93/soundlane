// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Đồng hồ mức nằm ngang: peak + vạch giữ đỉnh, xanh → vàng → đỏ.

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Role, StyledExt};

/// Đổi biên độ tuyến tính (peak) ra dB, kẹp ở đáy đồng hồ.
pub fn db_from_peak(peak: f32) -> f32 {
    if peak.is_finite() && peak > 0.0 {
        (20.0 * peak.log10()).clamp(theme::METER_MIN_DB, 0.0)
    } else {
        theme::METER_MIN_DB
    }
}

/// Vị trí 0..1 của một mức dB trên thang đồng hồ.
fn frac(db: f32) -> f32 {
    ((db - theme::METER_MIN_DB) / -theme::METER_MIN_DB).clamp(0.0, 1.0)
}

#[derive(IntoElement)]
pub struct Meter {
    label: SharedString,
    level_db: f32,
    hold_db: f32,
    track_w: Pixels,
}

impl Meter {
    pub fn new(
        label: impl Into<SharedString>,
        level_db: f32,
        hold_db: f32,
        track_w: Pixels,
    ) -> Self {
        Self {
            label: label.into(),
            level_db,
            hold_db,
            track_w,
        }
    }
}

impl RenderOnce for Meter {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let w = self.track_w;
        let level = frac(self.level_db);
        // Ba vùng màu; mỗi vùng chỉ vẽ phần nằm dưới mức hiện tại.
        let zones = [
            (0.0, frac(-12.0), theme::ok()),
            (frac(-12.0), frac(-3.0), theme::warn()),
            (frac(-3.0), 1.0, theme::danger()),
        ];
        let readout = if self.level_db <= theme::METER_MIN_DB + 0.5 {
            "-∞".to_string()
        } else {
            format!("{:.0}", self.level_db)
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme::S8)
            .child(
                div()
                    .text_role(Role::Caption)
                    .w(theme::S32)
                    .child(self.label),
            )
            .child(
                div()
                    .relative()
                    .w(w)
                    .h(theme::BAR_H)
                    .rounded(theme::R4)
                    .bg(theme::surface())
                    .overflow_hidden()
                    .children(zones.into_iter().filter_map(|(lo, hi, color)| {
                        let visible = level.min(hi) - lo;
                        (visible > 0.0).then(|| {
                            div()
                                .absolute()
                                .top_0()
                                .h_full()
                                .left(w * lo)
                                .w(w * visible)
                                .bg(color)
                        })
                    }))
                    .when(self.hold_db > theme::METER_MIN_DB + 0.5, |d| {
                        let x = (w * frac(self.hold_db) - theme::HOLD_W).max(px(0.));
                        d.child(
                            div()
                                .absolute()
                                .top_0()
                                .h_full()
                                .left(x)
                                .w(theme::HOLD_W)
                                .bg(theme::meter_color(self.hold_db)),
                        )
                    }),
            )
            .child(
                div()
                    .text_role(Role::Mono)
                    .w(theme::S32)
                    .flex()
                    .justify_end()
                    .child(readout),
            )
    }
}

#[cfg(test)]
mod tests {
    // Không `use super::*`: glob của gpui_kit kéo theo macro `test` của GPUI đè `#[test]`.
    use super::{db_from_peak, frac};
    use crate::theme;

    #[test]
    fn peak_to_db() {
        assert_eq!(db_from_peak(0.0), theme::METER_MIN_DB);
        assert_eq!(db_from_peak(f32::NAN), theme::METER_MIN_DB);
        assert!((db_from_peak(1.0)).abs() < 1e-4);
        assert!((db_from_peak(0.5) + 6.02).abs() < 0.05);
        assert_eq!(db_from_peak(2.0), 0.0);
    }

    #[test]
    fn frac_is_clamped() {
        assert_eq!(frac(-100.0), 0.0);
        assert_eq!(frac(10.0), 1.0);
        assert!((frac(-30.0) - 0.5).abs() < 1e-6);
    }
}
