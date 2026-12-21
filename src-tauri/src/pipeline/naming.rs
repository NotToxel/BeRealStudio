use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::LazyLock};

static SUFFIXES: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/lib/exportSuffixes.json"))
        .expect("export suffixes")
});

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Naming {
    branded: bool,
    compact: bool,
    camera_labels: bool,
}

impl Naming {
    pub fn stem(&self, time: &str, kind: &str, reversed: bool) -> String {
        let suffix = match kind {
            "primary" | "secondary" | "bts" => kind,
            _ => SUFFIXES.get(kind).map(String::as_str).unwrap_or("combined"),
        };
        let suffix = match (self.camera_labels, suffix) {
            (true, "primary") => "main",
            (true, "secondary") => "selfie",
            _ => suffix,
        };
        let stamp = if self.compact && time != "unknown-date" {
            time.replace('-', "")
        } else {
            time.to_owned()
        };
        let prefix = if self.branded { "BeReal_" } else { "" };
        let tail = if reversed { "_reversed" } else { "" };
        format!("{prefix}{stamp}_{suffix}{tail}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        let naming = Naming::default();
        assert_eq!(
            naming.stem("unknown-date", "primary_only", false),
            "unknown-date_primary"
        );
        assert_eq!(
            naming.stem("t", "combined_sidebyside", true),
            "t_sidebyside_reversed"
        );
        let custom = Naming {
            branded: true,
            compact: true,
            camera_labels: true,
        };
        assert_eq!(
            custom.stem("2024-07-14T18-32-05", "secondary_only", false),
            "BeReal_20240714T183205_selfie"
        );
    }
}
