use std::sync::OnceLock;
use chrono::{DateTime, FixedOffset, Local, Offset, Utc};
use chrono_tz::Tz;
use tzf_rs::DefaultFinder;
use crate::pipeline::types::Location;

static FINDER: OnceLock<DefaultFinder> = OnceLock::new();

fn finder() -> &'static DefaultFinder {
    FINDER.get_or_init(DefaultFinder::new)
}

/// Look up the IANA timezone name (e.g. "Europe/London", "America/New_York") for a given latitude and longitude.
pub fn lookup_iana_timezone(lat: f64, lon: f64) -> Option<&'static str> {
    if !lat.is_finite() || !lon.is_finite() {
        return None;
    }
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let tz_name = finder().get_tz_name(lon, lat);
    if tz_name.is_empty() {
        None
    } else {
        Some(tz_name)
    }
}

/// Structure representing a localized timestamp with its timezone offset information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalizedDateTime {
    /// The localized wall-clock datetime with fixed offset
    pub datetime: DateTime<FixedOffset>,
    /// Formatted wall-clock time string "YYYY:MM:DD HH:MM:SS" (EXIF format)
    pub exif_date_str: String,
    /// Formatted wall-clock time with subseconds "YYYY:MM:DD HH:MM:SS.3f"
    pub exif_date_sub_str: String,
    /// ISO-like filename prefix "YYYY-MM-DDTHH-MM-SS"
    pub filename_prefix: String,
    /// Formatted offset string like "+01:00", "-04:00", "+00:00"
    pub offset_str: String,
    /// IANA timezone identifier if resolved (e.g. "Europe/London")
    pub iana_tz: Option<String>,
}

/// Convert a UTC datetime into the local capture time taking into account GPS coordinates and DST.
/// If `adjust_timezone` is false, returns UTC representation.
/// If `adjust_timezone` is true and `location` is provided, resolves the IANA timezone for the coordinates.
/// If no location is provided, falls back to `fallback_timezone` if specified, or the host system's local timezone.
pub fn localize_post_time(
    utc_dt: &DateTime<Utc>,
    location: Option<&Location>,
    adjust_timezone: bool,
) -> LocalizedDateTime {
    localize_post_time_with_fallback(utc_dt, location, adjust_timezone, None)
}

/// Convert a UTC datetime into the local capture time with an explicit fallback timezone for photos lacking GPS.
pub fn localize_post_time_with_fallback(
    utc_dt: &DateTime<Utc>,
    location: Option<&Location>,
    adjust_timezone: bool,
    fallback_timezone: Option<&str>,
) -> LocalizedDateTime {
    if !adjust_timezone {
        let fixed_dt: DateTime<FixedOffset> = utc_dt.with_timezone(&FixedOffset::east_opt(0).unwrap());
        return LocalizedDateTime {
            datetime: fixed_dt,
            exif_date_str: utc_dt.format("%Y:%m:%d %H:%M:%S").to_string(),
            exif_date_sub_str: utc_dt.format("%Y:%m:%d %H:%M:%S%.3f").to_string(),
            filename_prefix: utc_dt.format("%Y-%m-%dT%H-%M-%S").to_string(),
            offset_str: "+00:00".to_string(),
            iana_tz: Some("UTC".to_string()),
        };
    }

    // 1. Try GPS spatial polygon lookup
    if let Some(loc) = location {
        if let Some(tz_name) = lookup_iana_timezone(loc.latitude, loc.longitude) {
            if let Ok(tz) = tz_name.parse::<Tz>() {
                let tz_dt = utc_dt.with_timezone(&tz);
                let fixed_dt: DateTime<FixedOffset> = tz_dt.with_timezone(&tz_dt.offset().fix());
                return LocalizedDateTime {
                    datetime: fixed_dt,
                    exif_date_str: fixed_dt.format("%Y:%m:%d %H:%M:%S").to_string(),
                    exif_date_sub_str: fixed_dt.format("%Y:%m:%d %H:%M:%S%.3f").to_string(),
                    filename_prefix: fixed_dt.format("%Y-%m-%dT%H-%M-%S").to_string(),
                    offset_str: fixed_dt.format("%:z").to_string(),
                    iana_tz: Some(tz_name.to_string()),
                };
            }
        }
    }

    // 2. Try explicit fallback timezone if specified
    if let Some(fb) = fallback_timezone.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if let Ok(tz) = fb.parse::<Tz>() {
            let tz_dt = utc_dt.with_timezone(&tz);
            let fixed_dt: DateTime<FixedOffset> = tz_dt.with_timezone(&tz_dt.offset().fix());
            return LocalizedDateTime {
                datetime: fixed_dt,
                exif_date_str: fixed_dt.format("%Y:%m:%d %H:%M:%S").to_string(),
                exif_date_sub_str: fixed_dt.format("%Y:%m:%d %H:%M:%S%.3f").to_string(),
                filename_prefix: fixed_dt.format("%Y-%m-%dT%H-%M-%S").to_string(),
                offset_str: fixed_dt.format("%:z").to_string(),
                iana_tz: Some(fb.to_string()),
            };
        }
    }

    // 3. Fallback: host system local timezone
    let local_dt: DateTime<Local> = utc_dt.with_timezone(&Local);
    let fixed_dt: DateTime<FixedOffset> = local_dt.with_timezone(&local_dt.offset().fix());
    LocalizedDateTime {
        datetime: fixed_dt,
        exif_date_str: fixed_dt.format("%Y:%m:%d %H:%M:%S").to_string(),
        exif_date_sub_str: fixed_dt.format("%Y:%m:%d %H:%M:%S%.3f").to_string(),
        filename_prefix: fixed_dt.format("%Y-%m-%dT%H-%M-%S").to_string(),
        offset_str: fixed_dt.format("%:z").to_string(),
        iana_tz: None,
    }
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimezoneOption {
    pub value: String,
    pub label: String,
}

/// Curated list of major world timezones with human-readable regional labels.
pub fn get_common_timezones() -> Vec<TimezoneOption> {
    let list = [
        ("Europe/London", "London, Edinburgh (GMT / BST, UTC+0/+1)"),
        ("Europe/Dublin", "Dublin (GMT / IST, UTC+0/+1)"),
        ("Europe/Paris", "Paris, Berlin, Rome, Madrid, Amsterdam (CET / CEST, UTC+1/+2)"),
        ("Europe/Bucharest", "Bucharest, Athens, Helsinki, Kyiv (EET / EEST, UTC+2/+3)"),
        ("Europe/Lisbon", "Lisbon (WET / WEST, UTC+0/+1)"),
        ("America/New_York", "New York, Toronto, Miami, Atlanta (EST / EDT, UTC-5/-4)"),
        ("America/Chicago", "Chicago, Dallas, Mexico City (CST / CDT, UTC-6/-5)"),
        ("America/Denver", "Denver, Salt Lake City (MST / MDT, UTC-7/-6)"),
        ("America/Phoenix", "Phoenix, Arizona (MST, UTC-7 no DST)"),
        ("America/Los_Angeles", "Los Angeles, San Francisco, Seattle, Vancouver (PST / PDT, UTC-8/-7)"),
        ("America/Sao_Paulo", "São Paulo, Rio de Janeiro (BRT, UTC-3)"),
        ("America/Buenos_Aires", "Buenos Aires (ART, UTC-3)"),
        ("Asia/Dubai", "Dubai, Abu Dhabi (GST, UTC+4)"),
        ("Asia/Kolkata", "India Standard Time (IST, UTC+5:30)"),
        ("Asia/Bangkok", "Bangkok, Jakarta, Hanoi (ICT, UTC+7)"),
        ("Asia/Singapore", "Singapore, Hong Kong, Beijing (SGT / HKT / CST, UTC+8)"),
        ("Asia/Tokyo", "Tokyo, Seoul (JST / KST, UTC+9)"),
        ("Australia/Sydney", "Sydney, Melbourne, Canberra (AEST / AEDT, UTC+10/+11)"),
        ("Australia/Perth", "Perth (AWST, UTC+8)"),
        ("Pacific/Auckland", "Auckland, Wellington (NZST / NZDT, UTC+12/+13)"),
        ("Pacific/Honolulu", "Honolulu, Hawaii (HST, UTC-10)"),
        ("UTC", "Coordinated Universal Time (UTC+0)"),
    ];

    list.iter()
        .map(|(val, lbl)| TimezoneOption {
            value: val.to_string(),
            label: lbl.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_lookup_london_timezone() {
        let tz = lookup_iana_timezone(51.5074, -0.1278);
        assert_eq!(tz, Some("Europe/London"));
    }

    #[test]
    fn test_lookup_new_york_timezone() {
        let tz = lookup_iana_timezone(40.7128, -74.0060);
        assert_eq!(tz, Some("America/New_York"));
    }

    #[test]
    fn test_lookup_tokyo_timezone() {
        let tz = lookup_iana_timezone(35.6762, 139.6503);
        assert_eq!(tz, Some("Asia/Tokyo"));
    }

    #[test]
    fn test_bst_summer_vs_winter_dst_attribution() {
        let london_loc = Location {
            latitude: 51.5074,
            longitude: -0.1278,
        };

        // Summer: June 15, 2024 at 12:00:00 UTC -> BST (UTC+1), should be 13:00:00
        let summer_utc = Utc.with_ymd_and_hms(2024, 6, 15, 12, 0, 0).unwrap();
        let summer_local = localize_post_time(&summer_utc, Some(&london_loc), true);
        assert_eq!(summer_local.offset_str, "+01:00");
        assert_eq!(summer_local.exif_date_str, "2024:06:15 13:00:00");
        assert_eq!(summer_local.filename_prefix, "2024-06-15T13-00-00");
        assert_eq!(summer_local.iana_tz.as_deref(), Some("Europe/London"));

        // Winter: January 15, 2024 at 12:00:00 UTC -> GMT (UTC+0), should be 12:00:00
        let winter_utc = Utc.with_ymd_and_hms(2024, 1, 15, 12, 0, 0).unwrap();
        let winter_local = localize_post_time(&winter_utc, Some(&london_loc), true);
        assert_eq!(winter_local.offset_str, "+00:00");
        assert_eq!(winter_local.exif_date_str, "2024:01:15 12:00:00");
        assert_eq!(winter_local.filename_prefix, "2024-01-15T12-00-00");
    }

    #[test]
    fn test_adjust_timezone_disabled_returns_utc() {
        let london_loc = Location {
            latitude: 51.5074,
            longitude: -0.1278,
        };
        let summer_utc = Utc.with_ymd_and_hms(2024, 6, 15, 12, 0, 0).unwrap();
        let res = localize_post_time(&summer_utc, Some(&london_loc), false);
        assert_eq!(res.offset_str, "+00:00");
        assert_eq!(res.exif_date_str, "2024:06:15 12:00:00");
        assert_eq!(res.filename_prefix, "2024-06-15T12-00-00");
    }

    #[test]
    fn test_fallback_timezone_when_no_location() {
        let summer_utc = Utc.with_ymd_and_hms(2024, 6, 15, 12, 0, 0).unwrap();
        let res = localize_post_time_with_fallback(&summer_utc, None, true, Some("Europe/London"));
        assert_eq!(res.offset_str, "+01:00");
        assert_eq!(res.exif_date_str, "2024:06:15 13:00:00");
        assert_eq!(res.iana_tz.as_deref(), Some("Europe/London"));

        let res_ny = localize_post_time_with_fallback(&summer_utc, None, true, Some("America/New_York"));
        assert_eq!(res_ny.offset_str, "-04:00");
        assert_eq!(res_ny.exif_date_str, "2024:06:15 08:00:00");
        assert_eq!(res_ny.iana_tz.as_deref(), Some("America/New_York"));
    }
}
