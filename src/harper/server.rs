//! Private virtual documents over stdio. Only read diagnostics and single-document
//! edits. Never dispatch server commands, open URLs, or apply workspace changes.
use super::*;
use anyhow::{Context as _, Result, ensure};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Stdio},
    sync::mpsc,
};

fn executable() -> PathBuf {
    if let Some(path) = std::env::var_os("AXON_HARPER_LS") {
        return path.into();
    }
    #[cfg(target_os = "macos")]
    if let Some(contents) = crate::macos::contents() {
        return contents.join("Helpers/harper-ls");
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(bin) = exe.parent()
    {
        let name = if cfg!(windows) {
            "harper-ls.exe"
        } else {
            "harper-ls"
        };
        let bundled = bin.join("../lib/axon").join(name);
        if bundled.is_file() {
            return bundled;
        }
        if bin.ends_with("target/debug") || bin.ends_with("target/release") || cfg!(test) {
            let dev = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target/tools")
                .join(name);
            if dev.is_file() {
                return dev;
            }
        }
    }
    "harper-ls".into()
}

fn read_message(reader: &mut impl BufRead) -> Result<V> {
    let mut length = None;
    loop {
        let mut line = String::new();
        ensure!(reader.read_line(&mut line)? > 0, "Harper stopped");
        if line.trim().is_empty() {
            break;
        }
        if let Some(n) = line.strip_prefix("Content-Length:") {
            length = Some(n.trim().parse::<usize>()?);
        }
    }
    let len = length.context("Missing Harper message length")?;
    ensure!(len <= 16 * 1024 * 1024, "Harper response too large");
    let mut data = vec![0; len];
    reader.read_exact(&mut data)?;
    Ok(serde_json::from_slice(&data)?)
}

pub struct Server {
    child: Child,
    messages: mpsc::Receiver<V>,
    serial: u64,
    folder: tempfile::TempDir,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    pub fn start() -> Result<Self> {
        let folder = tempfile::tempdir()?;
        let mut child = crate::kernel::background_command(executable())
            .arg("--stdio")
            .current_dir(folder.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .context(if cfg!(windows) {
                "Harper unavailable • Run scripts/setup-windows.ps1 or set AXON_HARPER_LS"
            } else {
                "Harper unavailable • Run scripts/setup-harper.sh or set AXON_HARPER_LS"
            })?;
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let (tx, messages) = mpsc::sync_channel(16);
        std::thread::spawn(move || {
            while let Ok(message) = read_message(&mut reader) {
                if tx.send(message).is_err() {
                    break;
                }
            }
        });
        let mut server = Self {
            child,
            messages,
            serial: 0,
            folder,
        };
        server.call(
            "initialize",
            json!({"capabilities":{}, "rootUri":null, "processId":std::process::id()}),
        )?;
        server.send(json!({"method":"initialized","params":{}}))?;
        Ok(server)
    }
    fn send(&mut self, mut data: V) -> Result<()> {
        data["jsonrpc"] = json!("2.0");
        let data = serde_json::to_vec(&data)?;
        let stdin = self.child.stdin.as_mut().unwrap();
        write!(stdin, "Content-Length: {}\r\n\r\n", data.len())?;
        stdin.write_all(&data)?;
        Ok(())
    }
    fn receive(&mut self, uri: Option<&str>) -> Result<V> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let msg = self
                .messages
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .context("Harper timed out or stopped")?;
            if let Some(method) = msg["method"].as_str() {
                if !msg["id"].is_null() {
                    let result = match method {
                        "workspace/configuration" => {
                            json!([{"harper-ls":{"maxFileLength":MAX_BYTES}}])
                        }
                        _ => V::Null,
                    };
                    self.send(json!({"id":msg["id"],"result":result}))?;
                } else if method == "textDocument/publishDiagnostics"
                    && uri.is_some()
                    && msg["params"]["uri"].as_str() == uri
                {
                    return Ok(msg["params"]["diagnostics"].clone());
                }
            } else if uri.is_none() && msg["id"].as_u64() == Some(self.serial) {
                ensure!(
                    msg["error"].is_null(),
                    "Harper • {}",
                    msg["error"]["message"]
                );
                return Ok(msg["result"].clone());
            }
        }
    }
    fn call(&mut self, method: &str, params: V) -> Result<V> {
        self.serial += 1;
        self.send(json!({"id":self.serial,"method":method,"params":params}))?;
        self.receive(None)
    }

    pub fn check(&mut self, language: &str, source: &str) -> Result<Vec<Finding>> {
        // Harper publishes unversioned diagnostics. A unique URI per snapshot
        // prevents delayed results for an older edit from crossing documents.
        self.serial += 1;
        #[cfg(windows)]
        let uri = url::Url::from_file_path(
            self.folder
                .path()
                .join(format!("draft-{}.{}", self.serial, language)),
        )
        .map_err(|_| anyhow::anyhow!("Invalid Harper document path"))?
        .to_string();
        #[cfg(not(windows))]
        let uri = format!(
            "file://{}/draft-{}.{}",
            self.folder.path().display(),
            self.serial,
            language
        );
        self.send(
            json!({"method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"languageId":language,"text":source,"version":1
            }}}),
        )?;
        let raw = self.receive(Some(&uri))?;
        let mut diagnostics: Vec<lsp_types::Diagnostic> = serde_json::from_value(raw)?;
        diagnostics.sort_by_key(|d| d.range.start);
        let lines = source.split('\n').collect::<Vec<_>>();
        let mut findings = vec![];
        for mut diagnostic in diagnostics.into_iter().take(64) {
            let actions = self.call("textDocument/codeAction",json!({
                "textDocument":{"uri":uri},"range":diagnostic.range,"context":{"diagnostics":[diagnostic]}
            }))?;
            let mut fixes = Vec::new();
            for action in actions.as_array().into_iter().flatten() {
                if let Some(edits) = action["edit"]["changes"][&uri].as_array()
                    && let [edit] = edits.as_slice()
                    && let Ok(edit) = serde_json::from_value::<lsp_types::TextEdit>(edit.clone())
                    && edit.range == diagnostic.range
                {
                    fixes.push(edit.new_text);
                }
            }
            for pos in [&mut diagnostic.range.start, &mut diagnostic.range.end] {
                let line = lines.get(pos.line as usize).context("Invalid Harper row")?;
                pos.character = column(line, pos.character).context("Invalid Harper column")?;
            }
            findings.push(Finding { diagnostic, fixes });
        }
        self.send(json!({"method":"textDocument/didClose","params":{"textDocument":{"uri":uri}}}))?;
        Ok(findings)
    }
}

// LSP uses UTF-16 code units, GPUI's DiagnosticSet counts Unicode scalars.
fn column(line: &str, mut units: u32) -> Option<u32> {
    let mut chars = line.chars();
    let mut count = 0;
    while units > 0 {
        units = units.checked_sub(chars.next()?.len_utf16() as u32)?;
        count += 1;
    }
    Some(count)
}

#[cfg(test)]
mod tests {
    use super::{Server, column};
    #[test]
    fn unicode_columns() {
        assert_eq!(column("🙂 é", 1), None);
        assert_eq!(column("🙂 é", 4), Some(3));
        assert_eq!(column("é", 2), None);
    }

    #[test]
    #[ignore = "requires harper-ls from scripts/setup-harper.sh"]
    fn real_server() {
        let mut server = Server::start().unwrap();
        let issues = server
            .check("markdown", "🙂 This is is a sentnce.\n\n`wronng`")
            .unwrap();
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].diagnostic.range.start.character, 7);
        assert!(issues[1].fixes.contains(&"sentence".to_string()));
        assert!(
            server
                .check("markdown", "This is a sentence.")
                .unwrap()
                .is_empty()
        );
        let plain = server.check("plaintext", "This is a sentnce.").unwrap();
        assert_eq!(plain.len(), 1);
        let python = server
            .check("python", "sentnce = 42\n# This is a sentnce.")
            .unwrap();
        assert!(!python.is_empty());
        assert!(python.iter().all(|i| i.diagnostic.range.start.line == 1));
    }
}
