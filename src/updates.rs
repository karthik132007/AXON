mod install;

use crate::{Axon, kernel::background_command};
use anyhow::{Context as _, Result, ensure};
use gpui_kit::{Context, PromptButton, PromptLevel, Window};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

const REPOSITORY: &str = "https://github.com/karthik132007/AXON";
const LATEST_RELEASE: &str = "https://api.github.com/repos/karthik132007/AXON/releases/latest";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const MAX_ASSET: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Manual,
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    Arch,
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    LinuxPortable,
    #[cfg(all(windows, target_arch = "x86_64"))]
    WindowsSetup,
    #[cfg(all(windows, target_arch = "x86_64"))]
    WindowsPortable,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    MacDiskImage,
}

impl Mode {
    fn detect(exe: &Path) -> Self {
        #[allow(unused_variables)]
        let folder = exe.parent().and_then(Path::parent);
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            if exe == Path::new("/usr/bin/axon") && Path::new("/usr/bin/pacman").is_file() {
                return Self::Arch;
            }
            if exe.ends_with("bin/axon")
                && folder.is_some_and(|p| {
                    let bundle = p.join("setup-runtime.sh").is_file()
                        && p.join("share/axon/pyproject.toml").is_file();
                    let user_install = std::env::home_dir()
                        .and_then(|home| home.canonicalize().ok())
                        .is_some_and(|home| p.starts_with(home))
                        && p.join("share/applications/axon.desktop").is_file()
                        && p.join("lib/axon/harper-ls").is_file();
                    bundle || user_install
                })
            {
                return Self::LinuxPortable;
            }
        }
        #[cfg(all(windows, target_arch = "x86_64"))]
        if exe.ends_with("bin/axon.exe") {
            if folder.is_some_and(|p| p.join("share/axon/installed.txt").is_file()) {
                return Self::WindowsSetup;
            }
            if folder.is_some_and(|p| p.join("Setup AXON.cmd").is_file()) {
                return Self::WindowsPortable;
            }
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        if exe.ends_with("Contents/MacOS/AXON")
            && folder.is_some_and(|p| p.join("Resources/setup-runtime.sh").is_file())
        {
            return Self::MacDiskImage;
        }
        Self::Manual
    }

    fn asset(self) -> Option<&'static str> {
        Some(match self {
            Self::Manual => return None,
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Self::Arch if Path::new("/usr/bin/pkexec").is_file() => "AXON-linux-x64.pkg.tar.zst",
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Self::Arch => return None,
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Self::LinuxPortable => "AXON-linux-x64.tar.gz",
            #[cfg(all(windows, target_arch = "x86_64"))]
            Self::WindowsSetup => "AXON-windows-x64-setup.exe",
            #[cfg(all(windows, target_arch = "x86_64"))]
            Self::WindowsPortable => "AXON-windows-x64.zip",
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            Self::MacDiskImage => "AXON-macos-arm64.dmg",
        })
    }

    fn uses_disk_image(self) -> bool {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            self == Self::MacDiskImage
        }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        {
            false
        }
    }

    fn approval(self) -> &'static str {
        match self {
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Self::Arch => "The system package manager may ask for administrator approval.",
            #[cfg(all(windows, target_arch = "x86_64"))]
            Self::WindowsSetup => "Windows Setup may ask for administrator approval.",
            _ => "AXON will reopen your saved documents after the update.",
        }
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    state: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}

struct Offer {
    tag: String,
    asset: Option<Asset>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Asset {
    url: String,
    size: u64,
    sha256: String,
}

fn version(value: &str) -> Option<[u64; 3]> {
    let mut fields = value.split('.');
    let mut parts = [0; 3];
    for number in &mut parts {
        let field = fields.next()?;
        if field.is_empty()
            || (field.len() > 1 && field.starts_with('0'))
            || !field.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        *number = field.parse().ok()?;
    }
    fields.next().is_none().then_some(parts)
}

fn select_offer(release: Release, current: &str, package: Option<&str>) -> Option<Offer> {
    let tag = release.tag_name;
    if release.draft || release.prerelease || version(tag.strip_prefix('v')?)? <= version(current)?
    {
        return None;
    }
    let asset = package.and_then(|name| {
        let expected = format!("{REPOSITORY}/releases/download/{tag}/{name}");
        let asset = release.assets.into_iter().find(|a| a.name == name)?;
        let sha256 = asset.digest?.strip_prefix("sha256:")?.to_ascii_lowercase();
        (asset.state == "uploaded"
            && (1..=MAX_ASSET).contains(&asset.size)
            && asset.browser_download_url == expected
            && sha256.len() == 64
            && sha256.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then_some(Asset {
            url: expected,
            size: asset.size,
            sha256,
        })
    });
    Some(Offer { tag, asset })
}

fn curl_path() -> PathBuf {
    #[cfg(windows)]
    return install::windows_tool("curl.exe");
    #[cfg(not(windows))]
    PathBuf::from("/usr/bin/curl")
}

fn request(url: &str, file: &Path, limit: u64, timeout: u64) -> Result<u16> {
    let result = background_command(curl_path())
        .args([
            "--disable",
            "--silent",
            "--show-error",
            "--location",
            "--max-redirs",
            "5",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "10",
            "--header",
            "User-Agent: AXON-Updater",
            "--max-time",
            &timeout.to_string(),
            "--max-filesize",
            &limit.to_string(),
            "--write-out",
            "%{http_code}",
            "--output",
        ])
        .arg(file)
        .arg(url)
        .stdin(Stdio::null())
        .output()
        .context("Could not start the system HTTPS client")?;
    ensure!(result.status.success(), "GitHub download did not complete");
    Ok(std::str::from_utf8(&result.stdout)?.parse()?)
}

fn fetch_offer(exe: &Path) -> Result<Option<Offer>> {
    let response = tempfile::NamedTempFile::new()?;
    let limit = 1024 * 1024;
    match request(LATEST_RELEASE, response.path(), limit, 25)? {
        404 => Ok(None),
        200 => {
            ensure!(
                response.as_file().metadata()?.len() <= limit,
                "Release response is too large"
            );
            let mut bytes = Vec::new();
            File::open(response.path())?
                .take(limit + 1)
                .read_to_end(&mut bytes)?;
            Ok(select_offer(
                serde_json::from_slice(&bytes)
                    .context("GitHub returned invalid release metadata")?,
                CURRENT,
                Mode::detect(exe).asset(),
            ))
        }
        status => anyhow::bail!("GitHub update check returned HTTP {status}"),
    }
}

fn sha256(path: &Path) -> Result<String> {
    let mut digest = Sha256::new();
    let mut file = File::open(path)?;
    let mut buffer = [0; 64 * 1024];
    loop {
        let size = file.read(&mut buffer)?;
        if size == 0 {
            break;
        }
        digest.update(&buffer[..size]);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn verify(path: &Path, asset: &Asset) -> Result<()> {
    ensure!(
        fs::metadata(path)?.len() == asset.size,
        "Update download size did not match GitHub"
    );
    ensure!(
        sha256(path)? == asset.sha256,
        "Update download SHA-256 did not match GitHub"
    );
    Ok(())
}

#[derive(Default)]
pub struct Updater {
    busy: bool,
    seen: Option<String>,
    ready: Option<install::Prepared>,
}

impl Axon {
    pub fn start_update_checks(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.message = install::read_result().unwrap_or_else(|| std::mem::take(&mut self.message));
        if cfg!(debug_assertions)
            || cfg!(feature = "ui-smoke")
            || std::env::var_os("AXON_SMOKE_SECONDS").is_some()
            || std::env::current_exe().is_ok_and(|p| Mode::detect(&p) == Mode::Manual)
        {
            return;
        }
        cx.spawn_in(w, async move |weak, cx| {
            let mut delay = Duration::from_secs(12);
            loop {
                cx.background_executor().timer(delay).await;
                let Ok(shown) = cx.update(|w, cx| {
                    weak.update(cx, |s, cx| {
                        if s.prefs.is_some() || s.dialog.is_some() || w.has_active_prompt() {
                            return false;
                        }
                        s.check_for_updates(false, w, cx);
                        true
                    })
                    .unwrap_or(true)
                }) else {
                    return;
                };
                delay = Duration::from_secs(if shown { 6 * 60 * 60 } else { 30 });
            }
        })
        .detach();
    }

    pub fn check_for_updates(&mut self, manual: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.updates.busy {
            return;
        }
        if self.updates.ready.is_some() {
            if manual && let Some(update) = self.updates.ready.take() {
                self.apply_update(update, w, cx);
            }
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            self.message = "AXON could not locate its executable.".into();
            cx.notify();
            return;
        };
        self.updates.busy = true;
        if manual {
            self.message = "Checking for AXON updates…".into();
            cx.notify();
        }
        cx.spawn_in(w, async move |weak, cx| {
            let (exe, result) = cx
                .background_executor()
                .spawn(async move {
                    let result = fetch_offer(&exe);
                    (exe, result)
                })
                .await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |s, cx| {
                    s.updates.busy = false;
                    match result {
                        Ok(Some(offer))
                            if manual || s.updates.seen.as_ref() != Some(&offer.tag) =>
                        {
                            if s.prefs.is_some() || s.dialog.is_some() || w.has_active_prompt() {
                                s.message = format!(
                                    "AXON {} is available • Check for updates from Commands.",
                                    offer.tag
                                );
                            } else {
                                s.show_update(offer, exe, w, cx);
                            }
                        }
                        Ok(None) if manual => s.message = "AXON is up to date.".into(),
                        Err(error) if manual => {
                            s.message = format!("Update check failed • {error}")
                        }
                        _ => {}
                    }
                    cx.notify();
                })
            });
        })
        .detach();
    }

    fn show_update(&mut self, offer: Offer, exe: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        self.updates.seen = Some(offer.tag.clone());
        self.updates.busy = true;
        let mode = Mode::detect(&exe);
        let (action, detail) = if offer.asset.is_none() {
            (
                "Release notes",
                "Download the package for your installation from GitHub.",
            )
        } else if mode.uses_disk_image() {
            (
                "Open installer",
                "AXON will download and verify the disk image, then open it in macOS.",
            )
        } else {
            ("Install", mode.approval())
        };
        let response = w.prompt(
            PromptLevel::Info,
            &format!("AXON {} is available", offer.tag),
            Some(detail),
            &[PromptButton::cancel("Later"), PromptButton::new(action)],
            cx,
        );
        cx.spawn_in(w, async move |weak, cx| {
            if response.await != Ok(1) {
                let _ = weak.update(cx, |s, _| s.updates.busy = false);
                return;
            }
            let Some(asset) = offer.asset else {
                let _ = weak.update(cx, |s, cx| {
                    s.updates.busy = false;
                    cx.open_url(&format!("{REPOSITORY}/releases/tag/{}", offer.tag));
                });
                return;
            };
            let _ = weak.update(cx, |s, cx| {
                s.message = format!("Downloading AXON {}…", offer.tag);
                cx.notify();
            });
            let prepared = cx
                .background_executor()
                .spawn(async move { install::Prepared::download(exe, offer.tag, asset) })
                .await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |s, cx| {
                    s.updates.busy = false;
                    match prepared {
                        Ok(prepared) => s.apply_update(prepared, w, cx),
                        Err(error) => s.message = format!("Update download failed • {error}"),
                    }
                    cx.notify();
                })
            });
        })
        .detach();
    }

    fn apply_update(&mut self, update: install::Prepared, w: &mut Window, cx: &mut Context<Self>) {
        if update.mode().uses_disk_image() {
            self.updates.busy = true;
            self.message = "Opening the verified AXON installer…".into();
            cx.spawn_in(w, async move |weak, cx| {
                let opened = cx
                    .background_executor()
                    .spawn(async move { update.open_disk_image() })
                    .await;
                let _ = weak.update(cx, |s, cx| {
                    s.updates.busy = false;
                    s.message = match opened {
                        Ok(()) => "Verified AXON installer opened in macOS.".into(),
                        Err(error) => format!("Unable to open the AXON installer • {error}"),
                    };
                    cx.notify();
                });
            })
            .detach();
        } else if self.prefs.is_some()
            || self.dialog.is_some()
            || w.has_active_prompt()
            || self.git.is_busy()
            || self.envs.is_busy()
            || self.dock.has_shells()
            || self.tabs.iter().any(|t| {
                t.dirty
                    || t.saving
                    || t.inflight.is_some()
                    || !t.running.is_empty()
                    || !t.queue.is_empty()
                    || t.live.attached()
                    || t.prompt.is_some()
            })
        {
            self.updates.ready = Some(update);
            self.message = "Update ready • Save edits, finish active work and close terminals, then choose Check for updates.".into();
        } else {
            self.persist();
            match update.handoff() {
                Ok(()) => cx.quit(),
                Err(error) => self.message = format!("Unable to start the AXON updater • {error}"),
            }
        }
        cx.notify();
    }
}

pub fn handle_worker() -> bool {
    install::handle_worker()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "AXON-linux-x64.tar.gz";

    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![ReleaseAsset {
                name: NAME.into(),
                state: "uploaded".into(),
                size: 3,
                digest: Some(
                    "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                        .into(),
                ),
                browser_download_url: format!("{REPOSITORY}/releases/download/{tag}/{NAME}"),
            }],
        }
    }

    #[test]
    fn only_newer_stable_versions_are_offered() {
        let offer = select_offer(release("v0.10.0"), "0.9.0", Some(NAME)).unwrap();
        assert!(offer.asset.is_some());
        for tag in [
            "v0.8.0",
            "v0.9.0",
            "v00.10.0",
            "0.10.0",
            "v0.10.0-rc.1",
            "v0.10.0+build",
        ] {
            assert!(
                select_offer(release(tag), "0.9.0", Some(NAME)).is_none(),
                "{tag}"
            );
        }
        let mut draft = release("v0.10.0");
        draft.draft = true;
        assert!(select_offer(draft, "0.9.0", Some(NAME)).is_none());
    }

    #[test]
    fn unsafe_or_missing_assets_only_offer_release_notes() {
        let mut untrusted = release("v0.10.0");
        untrusted.assets[0].browser_download_url = "https://example.com/update".into();
        assert!(
            select_offer(untrusted, "0.9.0", Some(NAME))
                .unwrap()
                .asset
                .is_none()
        );
        let mut missing_digest = release("v0.10.0");
        missing_digest.assets[0].digest = None;
        assert!(
            select_offer(missing_digest, "0.9.0", Some(NAME))
                .unwrap()
                .asset
                .is_none()
        );
        assert!(
            select_offer(release("v0.10.0"), "0.9.0", None)
                .unwrap()
                .asset
                .is_none()
        );
    }

    #[test]
    fn verification_checks_both_byte_length_and_sha256() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(NAME);
        let asset = select_offer(release("v0.10.0"), "0.9.0", Some(NAME))
            .unwrap()
            .asset
            .unwrap();
        fs::write(&path, b"abc").unwrap();
        verify(&path, &asset).unwrap();
        fs::write(&path, b"acc").unwrap();
        assert!(
            verify(&path, &asset)
                .unwrap_err()
                .to_string()
                .contains("SHA-256")
        );
        fs::write(&path, b"ab").unwrap();
        assert!(
            verify(&path, &asset)
                .unwrap_err()
                .to_string()
                .contains("size")
        );
    }
}
