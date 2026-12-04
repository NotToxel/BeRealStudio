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

use std::collections::HashSet;

/// Comprehensive list of world timezones, starting with curated major metropolitan hubs,
/// followed by all standard canonical IANA geographical timezones.
pub fn get_common_timezones() -> Vec<TimezoneOption> {
    let curated: &[(&str, &str)] = &[
        ("Europe/London", "London, Edinburgh (GMT / BST, UTC+0/+1)"),
        ("Europe/Dublin", "Dublin (GMT / IST, UTC+0/+1)"),
        ("Europe/Paris", "Paris (CET / CEST, UTC+1/+2)"),
        ("Europe/Berlin", "Berlin, Frankfurt (CET / CEST, UTC+1/+2)"),
        ("Europe/Rome", "Rome, Milan (CET / CEST, UTC+1/+2)"),
        ("Europe/Madrid", "Madrid, Barcelona (CET / CEST, UTC+1/+2)"),
        ("Europe/Amsterdam", "Amsterdam, Rotterdam (CET / CEST, UTC+1/+2)"),
        ("Europe/Brussels", "Brussels (CET / CEST, UTC+1/+2)"),
        ("Europe/Zurich", "Zurich, Geneva (CET / CEST, UTC+1/+2)"),
        ("Europe/Vienna", "Vienna (CET / CEST, UTC+1/+2)"),
        ("Europe/Stockholm", "Stockholm (CET / CEST, UTC+1/+2)"),
        ("Europe/Oslo", "Oslo (CET / CEST, UTC+1/+2)"),
        ("Europe/Copenhagen", "Copenhagen (CET / CEST, UTC+1/+2)"),
        ("Europe/Helsinki", "Helsinki (EET / EEST, UTC+2/+3)"),
        ("Europe/Warsaw", "Warsaw (CET / CEST, UTC+1/+2)"),
        ("Europe/Prague", "Prague (CET / CEST, UTC+1/+2)"),
        ("Europe/Budapest", "Budapest (CET / CEST, UTC+1/+2)"),
        ("Europe/Bucharest", "Bucharest (EET / EEST, UTC+2/+3)"),
        ("Europe/Athens", "Athens (EET / EEST, UTC+2/+3)"),
        ("Europe/Kyiv", "Kyiv (EET / EEST, UTC+2/+3)"),
        ("Europe/Lisbon", "Lisbon, Porto (WET / WEST, UTC+0/+1)"),
        ("America/New_York", "New York, Miami, Atlanta (EST / EDT, UTC-5/-4)"),
        ("America/Chicago", "Chicago, Dallas, Houston, Minneapolis (CST / CDT, UTC-6/-5)"),
        ("America/Denver", "Denver, Salt Lake City (MST / MDT, UTC-7/-6)"),
        ("America/Phoenix", "Phoenix, Arizona (MST, UTC-7 no DST)"),
        ("America/Los_Angeles", "Los Angeles, San Francisco, Seattle (PST / PDT, UTC-8/-7)"),
        ("America/Anchorage", "Anchorage, Alaska (AKST / AKDT, UTC-9/-8)"),
        ("America/Toronto", "Toronto, Montreal, Ottawa (EST / EDT, UTC-5/-4)"),
        ("America/Vancouver", "Vancouver, Victoria (PST / PDT, UTC-8/-7)"),
        ("America/Mexico_City", "Mexico City, Guadalajara (CST, UTC-6)"),
        ("America/Bogota", "Bogotá, Colombia (COT, UTC-5)"),
        ("America/Lima", "Lima, Peru (PET, UTC-5)"),
        ("America/Santiago", "Santiago, Chile (CLT / CLST, UTC-4/-3)"),
        ("America/Sao_Paulo", "São Paulo, Rio de Janeiro (BRT, UTC-3)"),
        ("America/Buenos_Aires", "Buenos Aires, Argentina (ART, UTC-3)"),
        ("Asia/Dubai", "Dubai, Abu Dhabi (GST, UTC+4)"),
        ("Asia/Riyadh", "Riyadh, Saudi Arabia (AST, UTC+3)"),
        ("Asia/Jerusalem", "Jerusalem, Tel Aviv (IST / IDT, UTC+2/+3)"),
        ("Asia/Kolkata", "India Standard Time - Mumbai, Delhi (IST, UTC+5:30)"),
        ("Asia/Dhaka", "Dhaka, Bangladesh (BST, UTC+6)"),
        ("Asia/Bangkok", "Bangkok, Hanoi, Jakarta (ICT, UTC+7)"),
        ("Asia/Singapore", "Singapore (SGT, UTC+8)"),
        ("Asia/Hong_Kong", "Hong Kong (HKT, UTC+8)"),
        ("Asia/Shanghai", "Beijing, Shanghai (CST, UTC+8)"),
        ("Asia/Taipei", "Taipei, Taiwan (CST, UTC+8)"),
        ("Asia/Seoul", "Seoul, South Korea (KST, UTC+9)"),
        ("Asia/Tokyo", "Tokyo, Osaka (JST, UTC+9)"),
        ("Australia/Sydney", "Sydney, Melbourne, Canberra (AEST / AEDT, UTC+10/+11)"),
        ("Australia/Brisbane", "Brisbane (AEST, UTC+10 no DST)"),
        ("Australia/Adelaide", "Adelaide (ACST / ACDT, UTC+9:30/+10:30)"),
        ("Australia/Perth", "Perth (AWST, UTC+8)"),
        ("Pacific/Auckland", "Auckland, Wellington (NZST / NZDT, UTC+12/+13)"),
        ("Pacific/Honolulu", "Honolulu, Hawaii (HST, UTC-10)"),
        ("Africa/Cairo", "Cairo, Egypt (EEST, UTC+3)"),
        ("Africa/Johannesburg", "Johannesburg, Cape Town (SAST, UTC+2)"),
        ("Africa/Lagos", "Lagos, Nigeria (WAT, UTC+1)"),
        ("Africa/Nairobi", "Nairobi, Kenya (EAT, UTC+3)"),
        ("Africa/Casablanca", "Casablanca, Morocco (WET / WEST, UTC+1)"),
        ("Atlantic/Reykjavik", "Reykjavik, Iceland (GMT, UTC+0)"),
        ("UTC", "Coordinated Universal Time (UTC+0)"),
    ];

    let mut result = Vec::with_capacity(500);
    let mut seen = HashSet::with_capacity(500);

    // 1. Insert curated high-priority major hubs
    for (val, lbl) in curated {
        if seen.insert(val.to_string()) {
            result.push(TimezoneOption {
                value: val.to_string(),
                label: lbl.to_string(),
            });
        }
    }

    // 2. Enumerate all canonical geographical IANA zones from chrono_tz::TZ_VARIANTS
    let mut extra_zones = Vec::with_capacity(450);
    for tz in chrono_tz::TZ_VARIANTS {
        let name = tz.name();

        let is_geographical = name.starts_with("Africa/")
            || name.starts_with("America/")
            || name.starts_with("Antarctica/")
            || name.starts_with("Asia/")
            || name.starts_with("Atlantic/")
            || name.starts_with("Australia/")
            || name.starts_with("Europe/")
            || name.starts_with("Indian/")
            || name.starts_with("Pacific/");

        if !is_geographical || seen.contains(name) {
            continue;
        }

        let parts: Vec<&str> = name.split('/').collect();
        let region = parts[0];
        let city = parts[1..].join(" - ").replace('_', " ");

        let now = Utc::now().with_timezone(&tz);
        let offset = now.format("%:z").to_string();
        let abbr = now.format("%Z").to_string();

        let label = if !abbr.is_empty() && abbr != offset && !abbr.starts_with('+') && !abbr.starts_with('-') {
            format!("{}, {} ({}, UTC{})", city, region, abbr, offset)
        } else {
            format!("{}, {} (UTC{})", city, region, offset)
        };

        extra_zones.push(TimezoneOption {
            value: name.to_string(),
            label,
        });
    }

    extra_zones.sort_by(|a, b| a.value.cmp(&b.value));

    for tz in extra_zones {
        if seen.insert(tz.value.clone()) {
            result.push(tz);
        }
    }

    result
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

    #[test]
    fn test_comprehensive_timezones_list() {
        let tzs = get_common_timezones();
        assert!(tzs.len() > 350, "Expected over 350 world timezones, got {}", tzs.len());

        let has_berlin = tzs.iter().any(|t| t.value == "Europe/Berlin");
        let has_tokyo = tzs.iter().any(|t| t.value == "Asia/Tokyo");
        let has_vancouver = tzs.iter().any(|t| t.value == "America/Vancouver");
        let has_cairo = tzs.iter().any(|t| t.value == "Africa/Cairo");
        let has_sydney = tzs.iter().any(|t| t.value == "Australia/Sydney");
        let has_utc = tzs.iter().any(|t| t.value == "UTC");

        assert!(has_berlin);
        assert!(has_tokyo);
        assert!(has_vancouver);
        assert!(has_cairo);
        assert!(has_sydney);
        assert!(has_utc);
    }
}
