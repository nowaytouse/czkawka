use serde::{Deserialize, Serialize};

use crate::FileSizeMode;

/// Preserve the three preset keys for older builds. Only five filter states are meaningful.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "SavedSize", into = "SavedSize")]
pub(crate) enum SizeFilter {
    Any { limited: bool },
    Different { limited: bool },
    Equal,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct SavedSize {
    similar_images_sub_ignore_same_size: bool,
    similar_images_sub_only_same_size: bool,
    similar_images_sub_size_ratio_enabled: bool,
}

// Slint stores 1.05 as a value just below 1.05. Restore decimal ticks for the inclusive
// size comparison, without rounding off-grid values from custom presets.
pub(super) fn ratio_from_slider(value: f32) -> f64 {
    let ratio = f64::from(value);
    let tick = (ratio * 100.0).round() / 100.0;
    if (tick as f32).to_bits() == value.to_bits() {
        tick
    } else {
        ratio
    }
}

impl SizeFilter {
    pub(crate) fn new(mode: FileSizeMode, limited: bool) -> Self {
        match mode {
            FileSizeMode::Any => Self::Any { limited },
            FileSizeMode::Different => Self::Different { limited },
            FileSizeMode::Equal => Self::Equal,
        }
    }

    pub(crate) fn mode(self) -> FileSizeMode {
        match self {
            Self::Any { .. } => FileSizeMode::Any,
            Self::Different { .. } => FileSizeMode::Different,
            Self::Equal => FileSizeMode::Equal,
        }
    }

    pub(crate) fn limited(self) -> bool {
        match self {
            Self::Any { limited } | Self::Different { limited } => limited,
            Self::Equal => false,
        }
    }

    pub(crate) fn limit(self, ratio: f64) -> Option<f64> {
        self.limited().then_some(ratio.max(1.0))
    }
}

impl From<SavedSize> for SizeFilter {
    fn from(saved: SavedSize) -> Self {
        // Legacy preset loading gave "ignore same size" precedence over "only same size".
        let mode = if saved.similar_images_sub_ignore_same_size {
            FileSizeMode::Different
        } else if saved.similar_images_sub_only_same_size {
            FileSizeMode::Equal
        } else {
            FileSizeMode::Any
        };
        Self::new(mode, saved.similar_images_sub_size_ratio_enabled)
    }
}

impl From<SizeFilter> for SavedSize {
    fn from(filter: SizeFilter) -> Self {
        Self {
            similar_images_sub_ignore_same_size: filter.mode() == FileSizeMode::Different,
            similar_images_sub_only_same_size: filter.mode() == FileSizeMode::Equal,
            similar_images_sub_size_ratio_enabled: filter.limited(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::model::SettingsCustom;

    #[test]
    fn legacy_presets_normalize_before_scan_and_round_trip_for_older_builds() {
        use FileSizeMode::{Any, Different, Equal};

        let expected = [
            (Any, false),
            (Any, true),
            (Equal, false),
            (Equal, false),
            (Different, false),
            (Different, true),
            (Different, false),
            (Different, true),
        ];
        for (flags, (mode, limited)) in expected.into_iter().enumerate() {
            let preset: SettingsCustom = serde_json::from_value(serde_json::json!({
                "similar_images_sub_ignore_same_size": flags & 4 != 0,
                "similar_images_sub_only_same_size": flags & 2 != 0,
                "similar_images_sub_size_ratio_enabled": flags & 1 != 0,
                "similar_images_sub_size_ratio": 1.375,
            }))
            .unwrap();
            let filter = preset.similar_images_size;
            assert_eq!(filter.mode(), mode);
            assert_eq!(
                filter.limit(preset.similar_images_sub_size_ratio),
                limited.then_some(1.375)
            );
            assert_eq!(SizeFilter::new(mode, limited), filter);

            let saved = serde_json::to_value(preset).unwrap();
            assert_eq!(saved["similar_images_sub_ignore_same_size"], mode == Different);
            assert_eq!(saved["similar_images_sub_only_same_size"], mode == Equal);
            assert_eq!(saved["similar_images_sub_size_ratio_enabled"], limited);
            assert_eq!(saved["similar_images_sub_size_ratio"], 1.375);
            let restored: SettingsCustom = serde_json::from_value(saved).unwrap();
            assert_eq!(restored.similar_images_size, filter);
        }
    }

    #[test]
    fn all_slider_ticks_round_trip_without_coarsening_custom_presets() {
        for step in 100..=1000 {
            let expected = f64::from(step) / 100.0;
            assert_eq!(ratio_from_slider(expected as f32), expected);
        }
        assert_eq!(ratio_from_slider(1.375), 1.375);
        assert_eq!(ratio_from_slider(1.05_f32.next_down()), f64::from(1.05_f32.next_down()));
    }

    #[test]
    fn missing_keys_and_ratio_limits_are_safe() {
        let blank: SettingsCustom = serde_json::from_str("{}").unwrap();
        assert_eq!(blank.similar_images_size, SizeFilter::Any { limited: false });
        assert_eq!(SizeFilter::new(FileSizeMode::Equal, true).limit(2.0), None);
        assert_eq!(SizeFilter::new(FileSizeMode::Different, true).limit(0.5), Some(1.0));
    }
}
