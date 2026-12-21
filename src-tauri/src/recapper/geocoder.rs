use anyhow::{Context, Result};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    sync::{mpsc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use zip::ZipArchive;

use crate::pipeline::types::{DownloadProgressEvent, GeocodingMode, LocationRule, OfflineGeoDbStatus};
use crate::recapper::location_rules::{apply_rules, GeocodedAddress};

// Nominatim requires 1 req/sec max
const NOMINATIM_RATE_LIMIT_MS: u64 = 1100;

type GeocodeCache = HashMap<(GeocodingMode, i64, i64), GeocodedAddress>;
static GEOCODE_CACHE: OnceLock<Mutex<GeocodeCache>> = OnceLock::new();
static NEXT_ONLINE_LOOKUP: Mutex<Option<Instant>> = Mutex::new(None);
const CANCEL_POLL: Duration = Duration::from_millis(50);

// In-memory Spatial Grid for 200,000+ cities
static SPATIAL_GRID: OnceLock<Mutex<Option<SpatialGrid>>> = OnceLock::new();

fn cache() -> &'static Mutex<GeocodeCache> {
    GEOCODE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn spatial_grid_store() -> &'static Mutex<Option<SpatialGrid>> {
    SPATIAL_GRID.get_or_init(|| Mutex::new(None))
}

fn cache_key(mode: GeocodingMode, lat: f64, lon: f64) -> (GeocodingMode, i64, i64) {
    (mode, (lat * 1000.0).round() as i64, (lon * 1000.0).round() as i64)
}

#[derive(Debug, Clone)]
pub struct GeoCity {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub country_code: String,
    pub admin1_code: String,
}

fn names(data: &'static str) -> HashMap<&'static str, &'static str> {
    data.lines().filter_map(|line| line.split_once('\t')).collect()
}

// English names from the Studio ISO list in src/lib/countryFlags.ts.
pub fn country_code_to_name(code: &str) -> &'static str {
    static COUNTRIES: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let code = code.trim().to_ascii_uppercase();
    let code = match code.as_str() {
        "UK" => "GB",
        "XK" => return "Kosovo",
        other => other,
    };
    COUNTRIES.get_or_init(|| names(include_str!("countries.tsv")))
        .get(code).copied().unwrap_or_default()
}

// GeoNames admin1CodesASCII.txt, columns 1–2 (CC BY 4.0, www.geonames.org).
fn region_name(country: &str, code: &str) -> &'static str {
    static REGIONS: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let key = format!("{country}.{code}");
    let key = match key.as_str() {
        "RO.CT" => "RO.14",
        "ES.CT" => "ES.56",
        "FR.IDF" => "FR.11",
        other => other,
    };
    REGIONS.get_or_init(|| names(include_str!("admin1.tsv")))
        .get(key).copied().unwrap_or_default()
}

pub struct SpatialGrid {
    // Key: (floor(lat) as i16, floor(lon) as i16) -> cities in that 1°x1° cell (~111km)
    pub bins: HashMap<(i16, i16), Vec<GeoCity>>,
    pub total_count: usize,
}

impl Default for SpatialGrid {
    fn default() -> Self {
        Self::new()
    }
}

impl SpatialGrid {
    pub fn new() -> Self {
        let mut grid = Self {
            bins: HashMap::new(),
            total_count: 0,
        };
        grid.load_embedded_baseline();
        grid
    }

    pub fn insert(&mut self, city: GeoCity) {
        let key = (city.lat.floor() as i16, city.lon.floor() as i16);
        self.bins.entry(key).or_default().push(city);
        self.total_count += 1;
    }

    fn load_embedded_baseline(&mut self) {
        // Embedded baseline of major world cities & locations
        let baseline: &[(&str, f64, f64, &str, &str)] = &[
            // UK & Ireland
            ("London", 51.5074, -0.1278, "GB", "ENG"),
            ("Manchester", 53.4808, -2.2426, "GB", "ENG"),
            ("Birmingham", 52.4862, -1.8904, "GB", "ENG"),
            ("Edinburgh", 55.9533, -3.1883, "GB", "SCT"),
            ("Glasgow", 55.8642, -4.2518, "GB", "SCT"),
            ("Liverpool", 53.4084, -2.9916, "GB", "ENG"),
            ("Bristol", 51.4545, -2.5879, "GB", "ENG"),
            ("Oxford", 51.7520, -1.2577, "GB", "ENG"),
            ("Cambridge", 52.2053, 0.1218, "GB", "ENG"),
            ("Dublin", 53.3498, -6.2603, "IE", "L"),
            // Romania
            ("Constanța", 44.1792, 28.6498, "RO", "14"),
            ("Bucharest", 44.4268, 26.1025, "RO", "10"),
            ("Cluj-Napoca", 46.7712, 23.6236, "RO", "13"),
            ("Timișoara", 45.7537, 21.2257, "RO", "36"),
            ("Iași", 47.1585, 27.6014, "RO", "23"),
            ("Brașov", 45.6579, 25.6012, "RO", "09"),
            ("Sibiu", 45.7983, 24.1256, "RO", "33"),
            ("Mamaia", 44.2464, 28.6200, "RO", "14"),
            // Western Europe
            ("Paris", 48.8566, 2.3522, "FR", "11"),
            ("Marseille", 43.2965, 5.3698, "FR", "93"),
            ("Lyon", 45.7640, 4.8357, "FR", "84"),
            ("Nice", 43.7102, 7.2620, "FR", "93"),
            ("Berlin", 52.5200, 13.4050, "DE", "16"),
            ("Munich", 48.1351, 11.5820, "DE", "02"),
            ("Frankfurt", 50.1109, 8.6821, "DE", "05"),
            ("Hamburg", 53.5511, 9.9937, "DE", "04"),
            ("Amsterdam", 52.3676, 4.9041, "NL", "07"),
            ("Rotterdam", 51.9244, 4.4777, "NL", "11"),
            ("Brussels", 50.8503, 4.3517, "BE", "BRU"),
            ("Vienna", 48.2082, 16.3738, "AT", "09"),
            ("Zurich", 47.3769, 8.5417, "CH", "ZH"),
            ("Geneva", 46.2044, 6.1432, "CH", "GE"),
            ("Rome", 41.9028, 12.4964, "IT", "07"),
            ("Milan", 45.4642, 9.1900, "IT", "09"),
            ("Venice", 45.4408, 12.3155, "IT", "20"),
            ("Florence", 43.7696, 11.2558, "IT", "16"),
            ("Madrid", 40.4168, -3.7038, "ES", "29"),
            ("Barcelona", 41.3879, 2.1699, "ES", "56"),
            ("Lisbon", 38.7223, -9.1393, "PT", "14"),
            ("Porto", 41.1579, -8.6291, "PT", "17"),
            ("Stockholm", 59.3293, 18.0686, "SE", "26"),
            ("Oslo", 59.9139, 10.7522, "NO", "12"),
            ("Copenhagen", 55.6761, 12.5683, "DK", "17"),
            ("Helsinki", 60.1699, 24.9384, "FI", "01"),
            ("Athens", 37.9838, 23.7275, "GR", "ESYE31"),
            ("Prague", 50.0755, 14.4378, "CZ", "52"),
            ("Budapest", 47.4979, 19.0402, "HU", "05"),
            ("Warsaw", 52.2297, 21.0122, "PL", "78"),
            // North America
            ("New York", 40.7128, -74.0060, "US", "NY"),
            ("Los Angeles", 34.0522, -118.2437, "US", "CA"),
            ("Chicago", 41.8781, -87.6298, "US", "IL"),
            ("San Francisco", 37.7749, -122.4194, "US", "CA"),
            ("Miami", 25.7617, -80.1918, "US", "FL"),
            ("Seattle", 47.6062, -122.3321, "US", "WA"),
            ("Toronto", 43.6532, -79.3832, "CA", "08"),
            ("Vancouver", 49.2827, -123.1207, "CA", "02"),
            ("Montreal", 45.5017, -73.5673, "CA", "10"),
            // Asia & Oceania
            ("Tokyo", 35.6762, 139.6503, "JP", "40"),
            ("Seoul", 37.5665, 126.9780, "KR", "11"),
            ("Singapore", 1.3521, 103.8198, "SG", "00"),
            ("Sydney", -33.8688, 151.2093, "AU", "02"),
            ("Melbourne", -37.8136, 144.9631, "AU", "07"),
            ("Dubai", 25.2048, 55.2708, "AE", "03"),
        ];

        for &(name, lat, lon, country_code, admin1_code) in baseline {
            self.insert(GeoCity {
                name: name.to_string(),
                lat,
                lon,
                country_code: country_code.to_string(),
                admin1_code: admin1_code.to_string(),
            });
        }
    }

    pub fn find_nearest(&self, lat: f64, lon: f64) -> Option<&GeoCity> {
        let center_lat = lat.floor() as i16;
        let center_lon = lon.floor() as i16;

        let mut best_city: Option<&GeoCity> = None;
        let mut best_dist_sq = f64::MAX;

        // Search 3x3 surrounding bins (±1 degree covers ~220km diameter)
        for dlat in -1..=1 {
            for dlon in -1..=1 {
                let key = (center_lat + dlat, center_lon + dlon);
                if let Some(cities) = self.bins.get(&key) {
                    for city in cities {
                        let d_lat = city.lat - lat;
                        let d_lon = (city.lon - lon) * (lat.to_radians().cos());
                        let dist_sq = d_lat * d_lat + d_lon * d_lon;
                        if dist_sq < best_dist_sq {
                            best_dist_sq = dist_sq;
                            best_city = Some(city);
                        }
                    }
                }
            }
        }

        // If no city in 3x3 (e.g. remote ocean / desert), expand search to 5x5 bins
        if best_city.is_none() {
            for dlat in -2..=2 {
                for dlon in -2..=2 {
                    let key = (center_lat + dlat, center_lon + dlon);
                    if let Some(cities) = self.bins.get(&key) {
                        for city in cities {
                            let d_lat = city.lat - lat;
                            let d_lon = (city.lon - lon) * (lat.to_radians().cos());
                            let dist_sq = d_lat * d_lat + d_lon * d_lon;
                            if dist_sq < best_dist_sq {
                                best_dist_sq = dist_sq;
                                best_city = Some(city);
                            }
                        }
                    }
                }
            }
        }

        best_city
    }
}

pub fn get_geodata_dir(app: &AppHandle) -> Result<PathBuf> {
    let app_dir = app
        .path()
        .app_data_dir()
        .context("Failed to get app data directory")?;
    let geodata_dir = app_dir.join("geodata");
    std::fs::create_dir_all(&geodata_dir)?;
    Ok(geodata_dir)
}

/// Ultra Detailed is the only downloadable offline database.
pub fn get_geodata_path(app: &AppHandle) -> Result<PathBuf> {
    Ok(get_geodata_dir(app)?.join("cities500.txt"))
}

#[derive(serde::Serialize, serde::Deserialize)]
struct DatasetInfo {
    schema: u8,
    downloaded: i64,
    size: u64,
    modified: i64,
    cities: usize,
}

fn modified_ms(file: &std::fs::Metadata) -> Result<i64> {
    Ok(chrono::DateTime::<chrono::Utc>::from(file.modified()?).timestamp_millis())
}

pub fn check_offline_geodb_status(app: &AppHandle) -> OfflineGeoDbStatus {
    dataset_status(get_geodata_path(app).unwrap_or_default(), chrono::Utc::now().timestamp())
}

fn dataset_status(path: PathBuf, now: i64) -> OfflineGeoDbStatus {
    let file = std::fs::metadata(&path).ok().filter(|m| m.is_file());
    let size = file.as_ref().map_or(0, |m| m.len());
    let info = std::fs::read(path.with_extension("json")).ok()
        .and_then(|bytes| serde_json::from_slice::<DatasetInfo>(&bytes).ok())
        .filter(|i| i.schema == 1 && i.size == size && i.cities > 0
            && file.as_ref().and_then(|m| modified_ms(m).ok()) == Some(i.modified)
            && i.downloaded > 0 && i.downloaded <= now);
    let installed = size > 500_000;
    let date = info.as_ref().and_then(|i| chrono::DateTime::from_timestamp(i.downloaded, 0));
    OfflineGeoDbStatus {
        is_installed: installed,
        is_stale: installed && info.as_ref().is_none_or(|i| now - i.downloaded >= 90 * 86400),
        file_size_bytes: size,
        city_count: info.map_or(0, |i| i.cities),
        path: path.to_string_lossy().into_owned(),
        version: date.map_or_else(|| "Download date unknown".into(),
            |d| format!("Downloaded {}", d.format("%Y-%m-%d"))),
    }
}

pub fn delete_offline_geodb_file(app: &AppHandle) -> Result<()> {
    let dir = get_geodata_dir(app)?;
    // Also clean up datasets downloaded by older versions.
    for filename in ["cities500.json", "cities500.txt", "cities5000.txt", "cities15000.txt"] {
        let path = dir.join(filename);
        if path.exists() {
            std::fs::remove_file(&path)?;
        }
    }
    if let Ok(mut g) = spatial_grid_store().lock() {
        *g = None;
    }
    clear_cache();
    Ok(())
}

pub fn load_spatial_grid(app: &AppHandle) -> Result<()> {
    load_spatial_grid_until(app, || false)
}

pub(crate) fn load_spatial_grid_until(app: &AppHandle, is_cancelled: impl Fn() -> bool) -> Result<()> {
    let path = get_geodata_path(app)?;
    if !path.exists() {
        anyhow::bail!("Offline geocoding database does not exist: {}", path.display());
    }

    let file = File::open(&path)?;
    let reader = BufReader::new(file);
    let mut grid = SpatialGrid::new();

    for line in reader.lines() {
        anyhow::ensure!(!is_cancelled(), "Location lookup cancelled");
        let line = match line {
            Ok(l) => l,
            Err(_) => continue,
        };
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 11 {
            continue;
        }

        let name = cols[1].trim().to_string();
        let lat: f64 = match cols[4].parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let lon: f64 = match cols[5].parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let country_code = cols[8].trim().to_uppercase();
        let admin1_code = cols[10].trim().to_string();

        grid.insert(GeoCity {
            name,
            lat,
            lon,
            country_code,
            admin1_code,
        });
    }

    if let Ok(mut g) = spatial_grid_store().lock() {
        *g = Some(grid);
    }

    Ok(())
}

pub async fn download_offline_geodb_stream(app: AppHandle) -> Result<()> {
    let (url, txt_filename, approx_bytes) = (
        "https://download.geonames.org/export/dump/cities500.zip",
        "cities500.txt",
        12_800_000u64,
    );

    let target_txt_path = get_geodata_path(&app)?;
    let dir = target_txt_path.parent().context("Missing geodata directory")?;

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .read_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(180))
        .build()?;

    let response = client.get(url).send().await?.error_for_status()?;
    let total_size = response.content_length().unwrap_or(approx_bytes);

    let bytes = response.bytes().await?;
    let downloaded = bytes.len() as u64;

    let _ = app.emit(
        "download-progress",
        DownloadProgressEvent {
            bytes_downloaded: downloaded,
            total_bytes: total_size,
            percentage: 95.0,
            speed_mbps: 0.0,
            status: "Extracting & indexing Ultra Detailed offline dataset...".to_string(),
        },
    );

    let mut archive = ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut entry = archive.by_name(txt_filename)?;
    let mut out = tempfile::NamedTempFile::new_in(dir)?;
    let size = std::io::copy(&mut entry, &mut out)?;
    out.flush()?;
    anyhow::ensure!(size > 500_000 && size == entry.size(), "Incomplete GeoNames dataset");
    out.persist(&target_txt_path)?;

    // Refresh cached locations and load the in-memory spatial index.
    clear_cache();
    load_spatial_grid(&app)?;
    let info = DatasetInfo {
        schema: 1,
        downloaded: chrono::Utc::now().timestamp(),
        size,
        modified: modified_ms(&target_txt_path.metadata()?)?,
        cities: spatial_grid_city_count().saturating_sub(SpatialGrid::new().total_count),
    };
    let mut sidecar = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut sidecar, &info)?;
    sidecar.persist(target_txt_path.with_extension("json"))?;

    let _ = app.emit(
        "download-progress",
        DownloadProgressEvent {
            bytes_downloaded: downloaded,
            total_bytes: total_size,
            percentage: 100.0,
            speed_mbps: 0.0,
            status: "Ultra Detailed offline dataset ready!".to_string(),
        },
    );

    Ok(())
}

/// Resolve GPS coordinates to a display string using the chosen geocoding mode.
pub fn resolve_location(
    lat: f64,
    lon: f64,
    rules: &[LocationRule],
    mode: &GeocodingMode,
    app: Option<&AppHandle>,
) -> String {
    try_resolve_location(lat, lon, rules, mode, app, || false).unwrap_or_default()
}

pub fn try_resolve_location(
    lat: f64,
    lon: f64,
    rules: &[LocationRule],
    mode: &GeocodingMode,
    app: Option<&AppHandle>,
    is_cancelled: impl Fn() -> bool,
) -> Result<String> {
    anyhow::ensure!(!is_cancelled(), "Location lookup cancelled");
    let key = cache_key(*mode, lat, lon);
    if let Ok(cache) = cache().lock() {
        if let Some(cached) = cache.get(&key) {
            return Ok(apply_rules(cached, rules));
        }
    }

    let address = match mode {
        GeocodingMode::Online => Some(geocode_online(lat, lon, is_cancelled)?),
        GeocodingMode::Offline => geocode_offline(lat, lon, app, is_cancelled)?,
    };
    let Some(address) = address else { return Ok(String::new()) };

    let result = apply_rules(&address, rules);
    if let Ok(mut cache) = cache().lock() {
        cache.insert(key, address);
    }

    Ok(result)
}

/// Clear the geocode cache (e.g. when settings change).
pub fn clear_cache() {
    if let Ok(mut cache) = cache().lock() {
        cache.clear();
    }
}

/// Geocode via Nominatim public API. Rate-limited to 1 req/sec.
fn geocode_online(lat: f64, lon: f64, is_cancelled: impl Fn() -> bool) -> Result<GeocodedAddress> {
    loop {
        anyhow::ensure!(!is_cancelled(), "Location lookup cancelled");
        let now = Instant::now();
        let delay = {
            let mut next = NEXT_ONLINE_LOOKUP.lock().map_err(|_| anyhow::anyhow!("Location lookup unavailable"))?;
            match next.and_then(|next| next.checked_duration_since(now)) {
                Some(delay) => delay,
                None => {
                    *next = Some(now + Duration::from_millis(NOMINATIM_RATE_LIMIT_MS));
                    break;
                }
            }
        };
        std::thread::sleep(delay.min(CANCEL_POLL));
    }

    wait_for_online_lookup(is_cancelled, async move {
        static CLIENT: OnceLock<std::result::Result<reqwest::Client, reqwest::Error>> = OnceLock::new();
        let client = CLIENT.get_or_init(|| reqwest::Client::builder().build())
            .as_ref()
            .map_err(|error| anyhow::anyhow!("Could not start online location lookup: {error}"))?;
        let url = format!(
            "https://nominatim.openstreetmap.org/reverse?format=json&lat={lat}&lon={lon}&zoom=18&addressdetails=1"
        );
        let response = client.get(url)
            .header(reqwest::header::USER_AGENT, "BeRealStudio/1.2 (https://github.com/berealstudio)")
            .timeout(Duration::from_secs(6))
            .send().await
            .and_then(reqwest::Response::error_for_status)
            .context("Nominatim HTTP request failed")?
            .json().await
            .context("Nominatim returned invalid JSON")?;
        Ok(nominatim_address(&response))
    })
}

fn wait_for_online_lookup<T: Send + 'static>(
    is_cancelled: impl Fn() -> bool,
    lookup: impl std::future::Future<Output = Result<T>> + Send + 'static,
) -> Result<T> {
    anyhow::ensure!(!is_cancelled(), "Location lookup cancelled");
    let (sender, receiver) = mpsc::channel();
    let task = tauri::async_runtime::spawn(async move {
        let _ = sender.send(lookup.await);
    });
    loop {
        if is_cancelled() {
            task.abort();
            anyhow::bail!("Location lookup cancelled");
        }
        match receiver.recv_timeout(CANCEL_POLL) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => anyhow::bail!("Location lookup stopped"),
        }
    }
}

#[cfg(test)]
#[test]
fn cancelling_location_lookup_releases_a_pending_request() {
    let started = Instant::now();
    let result = wait_for_online_lookup(
        || started.elapsed() >= Duration::from_millis(75),
        std::future::pending::<Result<()>>(),
    );
    assert_eq!(result.unwrap_err().to_string(), "Location lookup cancelled");
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[cfg(test)]
#[test]
fn legacy_default_uses_offline_and_explicit_online_round_trips() {
    let saved = serde_json::from_str::<GeocodingMode>(r#""Online""#).unwrap();
    assert_eq!(saved, GeocodingMode::Offline);
    let explicit = serde_json::to_string(&GeocodingMode::Online).unwrap();
    assert_eq!(serde_json::from_str::<GeocodingMode>(&explicit).unwrap(), GeocodingMode::Online);
}

fn nominatim_address(response: &serde_json::Value) -> GeocodedAddress {
    let addr = &response["address"];
    GeocodedAddress {
        city: first_non_empty(&[
            addr["city"].as_str(),
            addr["town"].as_str(),
            addr["village"].as_str(),
            addr["hamlet"].as_str(),
            addr["county"].as_str(),
        ]),
        suburb: first_non_empty(&[
            addr["suburb"].as_str(),
            addr["neighbourhood"].as_str(),
            addr["district"].as_str(),
        ]),
        state: first_non_empty(&[addr["state"].as_str(), addr["province"].as_str()]),
        country: addr["country"].as_str().unwrap_or("").to_string(),
        country_code: addr["country_code"].as_str().unwrap_or("").to_string(),
        road: addr["road"].as_str().unwrap_or("").to_string(),
    }
}

pub fn spatial_grid_city_count() -> usize {
    spatial_grid_store()
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.total_count))
        .unwrap_or(0)
}

/// Offline geocoding with sub-millisecond 2D spatial grid lookup.
fn geocode_offline(lat: f64, lon: f64, app: Option<&AppHandle>, is_cancelled: impl Fn() -> bool) -> Result<Option<GeocodedAddress>> {
    let needs_load = {
        spatial_grid_store().lock().map(|g| g.is_none()).unwrap_or(true)
    };

    if needs_load {
        if let Some(app_handle) = app {
            let _ = load_spatial_grid_until(app_handle, &is_cancelled);
        }
    }

    anyhow::ensure!(!is_cancelled(), "Location lookup cancelled");
    if let Ok(store) = spatial_grid_store().lock() {
        if let Some(ref grid) = *store {
            if let Some(city) = grid.find_nearest(lat, lon) {
                return Ok(Some(offline_address(city)));
            }
        }
    }

    // Baseline grid fallback
    static BASELINE: OnceLock<SpatialGrid> = OnceLock::new();
    Ok(BASELINE.get_or_init(SpatialGrid::new).find_nearest(lat, lon).map(offline_address))
}

fn offline_address(city: &GeoCity) -> GeocodedAddress {
    let country_name = country_code_to_name(&city.country_code);
    GeocodedAddress {
        city: city.name.clone(),
        state: region_name(&city.country_code, &city.admin1_code).to_string(),
        country: if country_name.is_empty() { city.country_code.clone() } else { country_name.to_string() },
        country_code: city.country_code.clone(),
        ..Default::default()
    }
}

fn first_non_empty(options: &[Option<&str>]) -> String {
    options
        .iter()
        .flatten()
        .find(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_labels_and_freshness() -> Result<()> {
        assert_eq!(names(include_str!("countries.tsv")).len(), 249);
        assert_eq!(country_code_to_name("ke"), "Kenya");
        assert_eq!(region_name("GB", "ENG"), "England");
        assert_eq!(region_name("US", "CT"), "Connecticut");
        assert_eq!(region_name("IT", "16"), "Tuscany");
        assert_eq!(region_name("XX", "99"), "");
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("cities500.txt");
        File::create(&path)?.set_len(600_000)?;
        assert!(dataset_status(path.clone(), 100).is_stale);
        let info = DatasetInfo { schema: 1, size: 600_000, modified: modified_ms(&path.metadata()?)?, downloaded: 100, cities: 12 };
        std::fs::write(path.with_extension("json"), serde_json::to_vec(&info)?)?;
        assert!(!dataset_status(path.clone(), 101).is_stale);
        assert!(dataset_status(path.clone(), 100 + 90 * 86400).is_stale);
        File::create(&path)?.set_len(610_000)?;
        assert!(dataset_status(path, 101).is_stale);
        Ok(())
    }

    #[test]
    fn test_spatial_grid_nearest() {
        let mut grid = SpatialGrid::new();
        grid.insert(GeoCity {
            name: "London".into(),
            lat: 51.5074,
            lon: -0.1278,
            country_code: "GB".into(),
            admin1_code: "ENG".into(),
        });
        grid.insert(GeoCity {
            name: "Paris".into(),
            lat: 48.8566,
            lon: 2.3522,
            country_code: "FR".into(),
            admin1_code: "IDF".into(),
        });

        // Query point near London
        let nearest = grid.find_nearest(51.52, -0.10).expect("Should find London");
        assert_eq!(nearest.name, "London");
        assert_eq!(nearest.country_code, "GB");

        // Query point near Paris
        let nearest_fr = grid.find_nearest(48.80, 2.30).expect("Should find Paris");
        assert_eq!(nearest_fr.name, "Paris");
    }
}
