use crate::state::AppState;
use std::{sync::Mutex, time::Duration};
use tauri::{
    ipc::Channel,
    utils::{config::BundleType, platform::bundle_type},
    AppHandle, Manager, State,
};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Default)]
pub struct PendingUpdate {
    verified: Mutex<Option<(Update, Vec<u8>)>>,
    cancel: tokio::sync::watch::Sender<u64>,
}

fn cache_file(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path()
        .app_cache_dir()
        .ok()
        .map(|dir| dir.join("pending-update.bin"))
}

// Cached files are untrusted. Verify against the fresh manifest and embedded key.
fn cached_package(app: &AppHandle, update: &Update) -> Option<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use minisign_verify::{PublicKey, Signature};
    let decode = |s: &str| String::from_utf8(STANDARD.decode(s).ok()?).ok();
    let key = app.config().plugins.0.get("updater")?["pubkey"].as_str()?;
    let public = PublicKey::decode(&decode(key)?).ok()?;
    let signature = Signature::decode(&decode(&update.signature)?).ok()?;
    let bytes = std::fs::read(cache_file(app)?).ok()?;
    public.verify(&bytes, &signature, true).ok()?;
    Some(bytes)
}

#[derive(serde::Serialize)]
pub struct Release {
    version: String,
    notes: String,
    installable: bool,
}

fn installed(app: &AppHandle) -> bool {
    let configured = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|config| config["pubkey"].as_str())
        .is_some_and(|key| !key.is_empty());
    if !configured {
        return false;
    }
    // Bundle markers alone do not distinguish a standalone Mac binary.
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    match bundle_type() {
        Some(BundleType::Nsis) => exe.with_file_name("uninstall.exe").is_file(),
        Some(BundleType::App) => exe.parent().is_some_and(|dir| {
            dir.ends_with("Contents/MacOS")
                && dir
                    .ancestors()
                    .nth(2)
                    .and_then(|bundle| bundle.extension())
                    .is_some_and(|ext| ext == "app")
        }),
        Some(BundleType::AppImage) => std::env::var_os("APPIMAGE").is_some(),
        _ => false,
    }
}

fn newer_release(current: &str, tag: &str) -> Option<String> {
    let current = semver::Version::parse(current).ok()?;
    let release = semver::Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
    Some(
        if release.pre.is_empty() && release.cmp_precedence(&current).is_gt() {
            release.to_string()
        } else {
            String::new()
        },
    )
}

async fn signed_release(app: &AppHandle) -> Result<Option<Update>, String> {
    if !installed(app) {
        return Err("Use GitHub Releases for this installation.".into());
    }
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;
    let result = updater.check().await.map_err(|e| e.to_string())?;
    if let Some(update) = &result {
        let expected = format!(
            "https://github.com/NotToxel/BeRealStudio/releases/download/v{}/",
            update.version
        );
        if !update.download_url.as_str().starts_with(&expected)
            || newer_release(&app.package_info().version.to_string(), &update.version).as_deref()
                != Some(update.version.as_str())
        {
            return Err("Unexpected update source or version.".into());
        }
    }
    Ok(result)
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle, transfer_id: String) -> Result<Release, String> {
    let mut cancel = app.state::<PendingUpdate>().cancel.subscribe();
    tokio::select! {
        _ = cancel.changed() => Err("Check cancelled".into()),
        result = crate::commands::network::transfer(transfer_id, async {
            check_release(app).await.map_err(anyhow::Error::msg)
        }) => result.map_err(|e| e.to_string()),
    }
}

async fn check_release(app: AppHandle) -> Result<Release, String> {
    if installed(&app) {
        if let Ok(update) = signed_release(&app).await {
            return Ok(Release {
                version: update
                    .as_ref()
                    .map(|u| u.version.clone())
                    .unwrap_or_default(),
                notes: update.and_then(|u| u.body).unwrap_or_default(),
                installable: true,
            });
        }
    }
    // Portable packages and releases without a manifest can still link to GitHub.
    #[derive(serde::Deserialize)]
    struct GithubRelease {
        tag_name: String,
        body: Option<String>,
    }
    let unavailable = |_| "Could not reach GitHub.".to_string();
    let release = reqwest::Client::builder()
        .user_agent(concat!("BeRealStudio/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(unavailable)?
        .get("https://api.github.com/repos/NotToxel/BeRealStudio/releases/latest")
        .send()
        .await
        .map_err(unavailable)?
        .error_for_status()
        .map_err(unavailable)?
        .json::<GithubRelease>()
        .await
        .map_err(unavailable)?;
    Ok(Release {
        version: newer_release(&app.package_info().version.to_string(), &release.tag_name)
            .ok_or("Unrecognized release version.")?,
        notes: release.body.unwrap_or_default(),
        installable: false,
    })
}

#[tauri::command]
pub async fn download_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
    version: String,
    progress: Channel<(usize, Option<u64>)>,
) -> Result<(), String> {
    let mut cancel = pending.cancel.subscribe();
    let download = async {
        let mut update = signed_release(&app)
            .await?
            .filter(|u| u.version == version)
            .ok_or("Release changed. Check again.")?;
        if let Some(bytes) = cached_package(&app, &update) {
            return Ok::<_, String>((update, bytes));
        }
        update.timeout = Some(Duration::from_secs(600));
        let mut received = 0;
        let mut last = 0;
        // The plugin verifies the signature before returning the bytes.
        let (activity, mut heartbeat) = tokio::sync::watch::channel(());
        let package = update.download(
                |count, total| {
                    activity.send_replace(());
                    received += count;
                    if received - last >= 262144 || Some(received as u64) == total {
                        let _ = progress.send((received, total));
                        last = received;
                    }
                },
                || {},
            );
        let bytes = tokio::select! {
            result = package => result.map_err(|e| e.to_string())?,
            _ = async {
                while let Ok(Ok(())) = tokio::time::timeout(Duration::from_secs(15), heartbeat.changed()).await {}
            } => return Err("Update download stalled. Retry when connected.".into()),
        };
        if let Some(path) = cache_file(&app) {
            if let Some(parent) = path.parent() {
                if std::fs::create_dir_all(parent).is_ok() {
                    if let Ok(mut file) = tempfile::NamedTempFile::new_in(parent) {
                        use std::io::Write;
                        if file.write_all(&bytes).is_ok() {
                            let _ = file.persist(path);
                        }
                    }
                }
            }
        }
        Ok((update, bytes))
    };
    let (update, bytes) = tokio::select! {
        _ = cancel.changed() => return Err("Download cancelled".into()),
        result = download => result?,
    };
    *pending.verified.lock().map_err(|_| "Update unavailable")? = Some((update, bytes));
    Ok(())
}

#[tauri::command]
pub fn discard_update(app: AppHandle, pending: State<'_, PendingUpdate>) {
    pending
        .cancel
        .send_modify(|epoch| *epoch = epoch.wrapping_add(1));
    if let Some(path) = cache_file(&app) {
        let _ = std::fs::remove_file(path);
    }
    if let Ok(mut slot) = pending.verified.lock() {
        *slot = None;
    }
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, AppState>,
    pending: State<'_, PendingUpdate>,
    version: String,
) -> Result<(), String> {
    if !state.list_active_jobs().is_empty() {
        return Err("Processing is still running.".into());
    }
    let (update, bytes) = pending
        .verified
        .lock()
        .map_err(|_| "Update unavailable")?
        .take()
        .filter(|(u, _)| u.version == version)
        .ok_or("Download the update again.")?;
    if let Some(path) = cache_file(&app) {
        let _ = std::fs::remove_file(path);
    }
    update.install(bytes).map_err(|e| e.to_string())?;
    app.restart()
}

#[test]
fn compares_release_tags_by_precedence() {
    assert_eq!(newer_release("2.9.0", "v2.10.0").as_deref(), Some("2.10.0"));
    for tag in ["v2.9.0", "2.10.0+build", "3.0.0-beta.1"] {
        assert_eq!(newer_release("2.10.0", tag).as_deref(), Some(""));
    }
    assert_eq!(newer_release("2.10.0", "latest"), None);
}
