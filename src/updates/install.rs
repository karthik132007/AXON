use super::{Asset, Mode, REPOSITORY, background_command, request, sha256, verify, version};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{ChildStdin, Stdio},
    sync::OnceLock,
};
use tempfile::{Builder, TempDir};

// Keeping the pipe open for the lifetime of the UI process lets the worker
// wait for the real exit without polling a PID that could have been reused.
static EXIT_PIPE: OnceLock<ChildStdin> = OnceLock::new();
const WORKER: &str = "--axon-apply-update";

pub(super) struct Prepared {
    job: Job,
    directory: TempDir,
}

#[derive(Deserialize, Serialize)]
struct Job {
    exe: PathBuf,
    tag: String,
    directory: PathBuf,
    asset: Asset,
    previous_sha256: String,
}

#[derive(Deserialize, Serialize)]
struct Outcome {
    message: String,
    directory: String,
}

fn cache_dir() -> PathBuf {
    crate::state::home().join("updates")
}

impl Prepared {
    pub(super) fn download(exe: PathBuf, tag: String, asset: Asset) -> Result<Self> {
        #[cfg(target_os = "linux")]
        let previous_sha256 = sha256(Path::new("/proc/self/exe"))?;
        #[cfg(not(target_os = "linux"))]
        let previous_sha256 = sha256(&exe)?;
        let cache = if Mode::detect(&exe).uses_disk_image() {
            std::env::temp_dir()
        } else {
            cache_dir()
        };
        fs::create_dir_all(&cache)?;
        let directory = Builder::new()
            .prefix("install-")
            .tempdir_in(cache.canonicalize()?)?;
        let job = Job {
            exe,
            tag,
            directory: directory.path().to_owned(),
            asset,
            previous_sha256,
        };
        let path = job.package()?;
        let status = request(&job.asset.url, &path, job.asset.size, 600)?;
        ensure!(
            status == 200,
            "GitHub returned HTTP {status} for the update"
        );
        verify(&path, &job.asset)?;
        if cfg!(windows) {
            fs::copy(&job.exe, job.directory.join("axon-updater.exe"))?;
        }
        Ok(Self { job, directory })
    }

    pub(super) fn mode(&self) -> Mode {
        Mode::detect(&self.job.exe)
    }

    pub(super) fn open_disk_image(self) -> Result<()> {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            let image = self.job.package()?;
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs();
            // Preserve normal macOS checks for an internet download.
            checked(
                background_command("/usr/bin/xattr")
                    .args([
                        "-w",
                        "com.apple.quarantine",
                        &format!("0081;{stamp:x};AXON;"),
                    ])
                    .arg(&image),
                "Mark the disk image as downloaded",
            )?;
            checked(
                background_command("/usr/bin/open").arg(&image),
                "Open the disk image",
            )?;
            let _ = self.directory.keep();
            Ok(())
        }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        bail!("This platform does not use disk images")
    }

    pub(super) fn handoff(self) -> Result<()> {
        let worker = if cfg!(windows) {
            // Windows locks the image of a running process. Use a private copy
            // so the worker never holds the installed executable open.
            self.job.directory.join("axon-updater.exe")
        } else {
            self.job.exe.clone()
        };
        let mut child = background_command(worker)
            .arg(WORKER)
            .stdin(Stdio::piped())
            .spawn()
            .context("Could not launch the update worker")?;
        let mut pipe = child
            .stdin
            .take()
            .context("Update worker pipe is unavailable")?;
        serde_json::to_writer(&mut pipe, &self.job)?;
        pipe.write_all(b"\n")?;
        EXIT_PIPE
            .set(pipe)
            .map_err(|_| anyhow::anyhow!("An update is already starting"))?;
        let _ = self.directory.keep();
        Ok(())
    }
}

impl Job {
    fn package(&self) -> Result<PathBuf> {
        let name = Mode::detect(&self.exe)
            .asset()
            .context("This AXON installation has no in-app installer")?;
        let next = self.tag.strip_prefix('v').and_then(version);
        ensure!(
            next.zip(version(super::CURRENT))
                .is_some_and(|(next, current)| next > current),
            "Update version is invalid"
        );
        ensure!(
            self.asset.url == format!("{REPOSITORY}/releases/download/{}/{name}", self.tag),
            "Update package is not from the expected release"
        );
        Ok(self.directory.join(name))
    }

    fn install(&self) -> Result<()> {
        let cache = cache_dir().canonicalize()?;
        ensure!(
            self.directory.parent() == Some(cache.as_path()),
            "Update staging directory is invalid"
        );
        let lock = OpenOptions::new()
            .create(true)
            .append(true)
            .open(cache.join("install.lock"))?;
        lock.try_lock()
            .context("Another AXON update is in progress")?;
        let package = self.package()?;
        verify(&package, &self.asset)?;
        ensure!(
            sha256(&self.exe)? == self.previous_sha256,
            "AXON changed while the update was downloading"
        );

        match Mode::detect(&self.exe) {
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Mode::Arch => {
                let owner = background_command("/usr/bin/pacman")
                    .args(["-Qoq", "--"])
                    .arg(&self.exe)
                    .output()?;
                ensure!(
                    owner.status.success() && owner.stdout == b"axon\n",
                    "The Arch package manager does not own this AXON executable"
                );
                let installed = background_command("/usr/bin/pacman")
                    .args(["-Q", "axon"])
                    .output()?;
                ensure!(
                    installed.status.success(),
                    "Could not read the installed AXON package version"
                );
                let installed = std::str::from_utf8(&installed.stdout)?
                    .split_whitespace()
                    .nth(1)
                    .context("The installed AXON package version is missing")?;
                let target = self.tag.trim_start_matches('v');
                let comparison = background_command("/usr/bin/vercmp")
                    .args([target, installed])
                    .output()?;
                ensure!(
                    comparison.status.success() && comparison.stdout == b"1\n",
                    "The update is not newer than the installed Arch package"
                );
                checked(
                    background_command("/usr/bin/pkexec")
                        .args(["/usr/bin/pacman", "-U", "--noconfirm", "--"])
                        .arg(package),
                    "Install the Arch package",
                )
            }
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Mode::LinuxPortable => replace_portable(
                &self.exe,
                &package,
                Path::new("/usr/bin/tar"),
                "axon-linux-x86_64/bin/axon",
                b"\x7fELF",
            ),
            #[cfg(all(windows, target_arch = "x86_64"))]
            Mode::WindowsPortable => replace_portable(
                &self.exe,
                &package,
                &windows_tool("tar.exe"),
                "axon-windows-x86_64/bin/axon.exe",
                b"MZ",
            ),
            #[cfg(all(windows, target_arch = "x86_64"))]
            Mode::WindowsSetup => run_windows_setup(&package),
            _ => bail!("This AXON installation requires its platform installer"),
        }
    }
}

#[allow(dead_code)] // Used only by platform installers with a native command.
fn checked(command: &mut std::process::Command, description: &str) -> Result<()> {
    let status = command.status().with_context(|| description.to_owned())?;
    ensure!(status.success(), "{description} returned {status}");
    Ok(())
}

#[cfg(any(
    all(target_os = "linux", target_arch = "x86_64"),
    all(windows, target_arch = "x86_64")
))]
fn replace_portable(
    exe: &Path,
    archive: &Path,
    tar: &Path,
    entry: &str,
    magic: &[u8],
) -> Result<()> {
    use std::io::Seek;

    let folder = exe
        .parent()
        .context("AXON executable has no parent directory")?;
    let mut staged = Builder::new().prefix(".axon-update-").tempfile_in(folder)?;
    let mut child = background_command(tar)
        .arg("-xOf")
        .arg(archive)
        .arg("--")
        .arg(entry)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .context("Could not start the system archive reader")?;
    let output = child
        .stdout
        .take()
        .context("Archive output is unavailable")?;
    let limit = super::MAX_ASSET;
    let exported = io::copy(&mut output.take(limit + 1), &mut staged);
    if !exported.as_ref().is_ok_and(|size| *size <= limit) {
        let _ = child.kill();
    }
    let status = child.wait()?;
    ensure!(
        status.success() && (magic.len() as u64..=limit).contains(&exported?),
        "Update archive does not contain a valid AXON executable"
    );
    staged.rewind()?;
    let mut signature = vec![0; magic.len()];
    staged.read_exact(&mut signature)?;
    ensure!(
        signature == magic,
        "Update executable has the wrong file format"
    );
    staged
        .as_file()
        .set_permissions(fs::metadata(exe)?.permissions())?;
    staged.as_file().sync_all()?;
    // Persist atomically replaces the existing executable on the same volume.
    let mut replacement = staged;
    for _ in 0..20 {
        match replacement.persist(exe) {
            Ok(_) => return Ok(()),
            Err(error) if cfg!(windows) && matches!(error.error.raw_os_error(), Some(5 | 32)) => {
                replacement = error.file;
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            Err(error) => return Err(error.error).context("Replace the AXON executable"),
        }
    }
    bail!("Close other AXON windows before retrying the update")
}

#[cfg(windows)]
pub(super) fn windows_tool(name: &str) -> PathBuf {
    std::env::var_os("SystemRoot")
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
        .join("System32")
        .join(name)
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn run_windows_setup(package: &Path) -> Result<()> {
    use std::{os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, WAIT_OBJECT_0},
        System::{
            Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            },
            Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        },
        UI::Shell::{
            SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
        },
    };

    let mut zone = package.as_os_str().to_owned();
    zone.push(":Zone.Identifier");
    fs::write(PathBuf::from(zone), "[ZoneTransfer]\r\nZoneId=3\r\n")?;
    let file: Vec<u16> = package.as_os_str().encode_wide().chain([0]).collect();
    let args: Vec<u16> = "--update".encode_utf16().chain([0]).collect();
    let mut shell = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
        lpFile: file.as_ptr(),
        lpParameters: args.as_ptr(),
        nShow: 1,
        ..unsafe { std::mem::zeroed() }
    };
    // The strings and structure stay alive through the synchronous shell call.
    let error = unsafe {
        let flags = (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32;
        ensure!(
            CoInitializeEx(ptr::null(), flags) >= 0,
            "Initialize the Windows shell"
        );
        let opened = ShellExecuteExW(&mut shell);
        let error = (opened == 0 || shell.hProcess.is_null()).then(io::Error::last_os_error);
        CoUninitialize();
        error
    };
    if let Some(error) = error {
        return Err(error).context("Open Windows Setup");
    }
    let mut code = 1;
    // ShellExecuteExW transfers the process handle to this caller.
    let completed = unsafe {
        let waited = WaitForSingleObject(shell.hProcess, INFINITE);
        let status = waited == WAIT_OBJECT_0 && GetExitCodeProcess(shell.hProcess, &mut code) != 0;
        CloseHandle(shell.hProcess);
        status
    };
    ensure!(
        completed && code == 0,
        "Windows Setup did not finish the update"
    );
    Ok(())
}

pub(super) fn read_result() -> Option<String> {
    let file = cache_dir().join("result.json");
    let result: Outcome = serde_json::from_slice(&fs::read(&file).ok()?).ok()?;
    let _ = fs::remove_file(file);
    if result.directory.starts_with("install-")
        && Path::new(&result.directory).file_name() == Some(OsStr::new(&result.directory))
    {
        let _ = fs::remove_dir_all(cache_dir().join(result.directory));
    }
    Some(result.message)
}

fn worker() -> Result<()> {
    use std::io::BufRead;
    let mut pipe = io::stdin().lock();
    let mut envelope = Vec::new();
    (&mut pipe)
        .take(64 * 1024)
        .read_until(b'\n', &mut envelope)?;
    ensure!(envelope.ends_with(b"\n"), "Incomplete update handoff");
    let job: Job = serde_json::from_slice(&envelope)?;
    ensure!(pipe.read(&mut [0])? == 0, "Unexpected update handoff data");

    let message = match job.install() {
        Ok(()) => format!("AXON updated to {}.", job.tag),
        Err(error) => format!("Update failed • {error:#}"),
    };
    let stage = job
        .directory
        .file_name()
        .context("Update directory has no name")?;
    let result = Outcome {
        message,
        directory: stage.to_string_lossy().into_owned(),
    };
    let _ = crate::atomic(
        &cache_dir().join("result.json"),
        &serde_json::to_vec(&result)?,
        None,
    );
    background_command(&job.exe)
        .stdin(Stdio::null())
        .spawn()
        .context("Restart AXON")?;
    Ok(())
}

pub(super) fn handle_worker() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(OsStr::new(WORKER)) {
        return false;
    }
    if let Err(error) = worker() {
        eprintln!("AXON updater: {error:#}");
    }
    true
}
