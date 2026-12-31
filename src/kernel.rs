use anyhow::{Context, Result};
use async_channel::{Receiver, Sender, bounded};
use serde_json::{Value as V, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

pub fn venv_bin(root: &Path) -> PathBuf {
    root.join(if cfg!(windows) { "Scripts" } else { "bin" })
}

pub fn venv_python(root: &Path) -> PathBuf {
    venv_bin(root).join(if cfg!(windows) {
        "python.exe"
    } else {
        "python"
    })
}

pub fn background_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
        let mut command = command;
        command.creation_flags(CREATE_NO_WINDOW);
        command
    }
    #[cfg(not(windows))]
    command
}

pub fn python_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = background_command(program);
    if cfg!(windows) {
        command.args(["-X", "utf8"]);
    }
    command
}

#[cfg(axon_store)]
pub fn store_root() -> PathBuf {
    let exe = std::env::current_exe().expect("AXON Store executable");
    exe.parent()
        .and_then(Path::parent)
        .expect("AXON package root")
        .to_owned()
}

#[cfg(axon_store)]
pub fn bridge_python() -> PathBuf {
    store_root().join("python/python.exe")
}

#[cfg(not(axon_store))]
pub fn bridge_python() -> PathBuf {
    if let Some(path) = std::env::var_os("AXON_PYTHON") {
        return path.into();
    }
    #[cfg(target_os = "macos")]
    if crate::macos::contents().is_some() {
        let home = std::env::home_dir().expect("AXON needs a macOS home directory");
        return venv_python(&home.join("Library/Application Support/AXON/runtime-313"));
    }
    let exe = std::env::current_exe().unwrap_or_default();
    if let Some(bin) = exe.parent() {
        if bin.ends_with("target/debug") || bin.ends_with("target/release") {
            let dev = venv_python(&Path::new(env!("CARGO_MANIFEST_DIR")).join(".venv"));
            if dev.is_file() {
                return dev;
            }
        }
        if let Some(prefix) = bin.parent() {
            #[cfg(windows)]
            if prefix.join("share/axon/installed.txt").is_file()
                && let Some(local) = std::env::var_os("LOCALAPPDATA")
            {
                return venv_python(&Path::new(&local).join("AXON/runtime-313"));
            }
            let venv = venv_python(&prefix.join("share/axon/venv"));
            if venv.is_file() {
                return venv;
            }
        }
    }
    if cfg!(windows) {
        "python".into()
    } else {
        "python3".into()
    }
}

pub fn bridge_command() -> Result<Command> {
    let python = bridge_python();
    #[cfg(target_os = "macos")]
    if std::env::var_os("AXON_PYTHON").is_none()
        && crate::macos::contents().is_some()
        && !python.try_exists()?
    {
        anyhow::bail!(
            "Run Setup AXON.command on the disk image to install Python for this account."
        );
    }
    Ok(python_command(python))
}

pub fn worker(dir: &Path, tx: Sender<V>, rx: Receiver<V>) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let file = tmp.path().join("bridge.py");
    std::fs::write(&file, include_str!("../python/bridge.py"))?;
    std::fs::write(
        tmp.path().join("lens.py"),
        include_str!("../python/lens.py"),
    )?;
    std::fs::write(
        tmp.path().join("plots.py"),
        include_str!("../python/plots.py"),
    )?;
    std::fs::write(
        tmp.path().join("training.py"),
        include_str!("../python/training.py"),
    )?;
    std::fs::write(
        tmp.path().join("experiments.py"),
        include_str!("../python/experiments.py"),
    )?;
    std::fs::write(tmp.path().join("ml.py"), include_str!("../python/ml.py"))?;
    std::fs::write(
        tmp.path().join("live.py"),
        include_str!("../python/live.py"),
    )?;
    std::fs::write(
        tmp.path().join("live_kernel.py"),
        include_str!("../python/live_kernel.py"),
    )?;
    let mut child = bridge_command()?
        .args(["-I", "-u"])
        .arg(file)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context(if cfg!(axon_store) {
            "Repair Axon IDE in Windows Settings to restore its packaged Python runtime"
        } else if cfg!(windows) {
            "Run AXON Setup.exe, Setup AXON.cmd or scripts/setup-windows.ps1, or set AXON_PYTHON"
        } else if cfg!(target_os = "macos") {
            "Run AXON.app/Contents/Resources/setup-runtime.sh or scripts/setup.sh, or set AXON_PYTHON"
        } else {
            "Run scripts/setup.sh or set AXON_PYTHON"
        })?;
    let mut stdin = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    thread::spawn(move || {
        while let Ok(value) = rx.recv_blocking() {
            if writeln!(stdin, "{value}").is_err() {
                break;
            }
        }
    });
    let mut reader = BufReader::new(output);
    let result = (|| -> Result<()> {
        loop {
            let mut line = Vec::new();
            if reader
                .by_ref()
                .take(64 * 1024 * 1024)
                .read_until(b'\n', &mut line)?
                == 0
            {
                break;
            }
            anyhow::ensure!(line.last() == Some(&b'\n'), "Message exceeded 64 MiB");
            let msg: V = serde_json::from_slice(&line)?;
            anyhow::ensure!(
                msg["v"] == 1 && msg["event"].is_string(),
                "Invalid bridge response"
            );
            if tx.send_blocking(msg).is_err() {
                break;
            }
        }
        Ok(())
    })();
    drop(reader);
    let status = child.wait()?;
    result?;
    anyhow::ensure!(
        status.success(),
        "Bridge exited with {status}. Check AXON_PYTHON, jupyter_client and ipykernel."
    );
    Ok(())
}
pub fn launch(dir: PathBuf) -> (Sender<V>, Receiver<V>) {
    let (send, rx) = bounded(64);
    let (tx, inbox) = bounded(128);
    thread::spawn(move || {
        if let Err(e) = worker(&dir, tx.clone(), rx) {
            let _ = tx.send_blocking(json!({"event":"crash","message":format!("{e:#}")}));
        }
    });
    (send, inbox)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_app_uses_the_user_runtime_even_before_setup() {
        const CHILD: &str = "AXON_BUNDLE_TEST_HOME";
        if let Some(home) = std::env::var_os(CHILD) {
            let python =
                Path::new(&home).join("Library/Application Support/AXON/runtime-313/bin/python");
            assert_eq!(bridge_python(), python);
            let error = bridge_command().unwrap_err().to_string();
            assert!(error.contains("Setup AXON.command"), "{error}");
            assert!(!python.exists());
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("Test App.app/Contents/MacOS");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("AXON");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let status = Command::new(exe)
            .args([
                "--exact",
                "kernel::tests::mac_app_uses_the_user_runtime_even_before_setup",
            ])
            .env(CHILD, tmp.path())
            .env("HOME", tmp.path())
            .env_remove("AXON_PYTHON")
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn interpreter_paths_match_platform_virtualenv_layout() {
        let root = Path::new("env");
        if cfg!(windows) {
            assert_eq!(venv_bin(root), root.join("Scripts"));
            assert_eq!(venv_python(root), root.join("Scripts").join("python.exe"));
        } else {
            assert_eq!(venv_bin(root), root.join("bin"));
            assert_eq!(venv_python(root), root.join("bin").join("python"));
        }
    }

    #[test]
    fn python_command_uses_utf8_mode_on_windows() {
        let command = python_command("python");
        let args = command.get_args().collect::<Vec<_>>();
        if cfg!(windows) {
            assert_eq!(args, ["-X", "utf8"]);
        } else {
            assert!(args.is_empty());
        }
    }
}
