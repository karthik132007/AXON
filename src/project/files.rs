//! Local project operations. Never follow links during recursive scans or copies.
use super::*;
use anyhow::{Context as _, ensure};
#[cfg(unix)]
use rustix::fs::{CWD, RenameFlags, renameat_with};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::document_path;

#[cfg(target_os = "macos")]
pub(crate) fn document_path(path: PathBuf, _roots: &[PathBuf]) -> std::io::Result<PathBuf> {
    // Finder and TMPDIR can name the same project as /private/var or /var.
    // Keep the last component untouched so saves still reject file symlinks.
    match (path.parent(), path.file_name()) {
        (Some(dir), Some(name)) if !dir.as_os_str().is_empty() => {
            Ok(dir.canonicalize()?.join(name))
        }
        _ => Ok(path),
    }
}

pub fn notebook(path: &Path) -> bool {
    path.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("ipynb"))
}
pub fn read_document(path: &Path) -> anyhow::Result<(Book, Vec<u8>)> {
    let meta = path.metadata()?;
    ensure!(meta.is_file(), "Select a regular file");
    let is_book = notebook(path);
    ensure!(
        is_book || meta.len() <= 8 * 1024 * 1024,
        "Text editor limit is 8 MiB"
    );
    let bytes = fs::read(path)?;
    let book = if is_book {
        Book::parse(&bytes)?
    } else {
        ensure!(
            !bytes.contains(&0),
            "Binary file • text editing unavailable"
        );
        let source = std::str::from_utf8(&bytes).context("This file isn't UTF-8 text")?;
        let mut b = Book::default();
        let python = path.extension().is_some_and(|x| x == "py" || x == "pyi");
        b.cells = vec![Cell::new(
            if python { "code" } else { "raw" },
            &source.replace("\r\n", "\n"),
        )];
        b
    };
    Ok((book, bytes))
}
pub fn text_bytes(book: &Book, original: Option<&[u8]>) -> Vec<u8> {
    let text = book.cells[0].source();
    if original.is_some_and(|b| b.windows(2).any(|v| v == b"\r\n")) {
        text.replace("\r\n", "\n")
            .replace('\n', "\r\n")
            .into_bytes()
    } else {
        text.into_bytes()
    }
}
/// Markdown and notebook previews may read regular files below the document directory.
/// Resolve relative to an open directory without following symlinks, including
/// intermediate components. Never block the worker on a FIFO.
pub fn preview_bytes(root: &Path, relative: &Path) -> Option<Vec<u8>> {
    const MAX: u64 = 16 * 1024 * 1024;
    #[cfg(unix)]
    {
        use rustix::fs::{Mode, OFlags};
        use std::io::Read;
        let dir = fs::File::open(root).ok()?;
        let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
        #[cfg(target_os = "macos")]
        let fd = {
            use std::path::Component;
            // NOFOLLOW_ANY rejects links in every component. Also forbid
            // absolute paths and parent traversal before the single open.
            if !relative
                .components()
                .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
            {
                return None;
            }
            rustix::fs::openat(&dir, relative, flags | OFlags::NOFOLLOW_ANY, Mode::empty()).ok()?
        };
        #[cfg(not(target_os = "macos"))]
        let fd = rustix::fs::openat2(
            &dir,
            relative,
            flags,
            Mode::empty(),
            rustix::fs::ResolveFlags::BENEATH | rustix::fs::ResolveFlags::NO_SYMLINKS,
        )
        .ok()?;
        let file = fs::File::from(fd);
        let meta = file.metadata().ok()?;
        if !meta.is_file() || meta.len() > MAX {
            return None;
        }
        let mut data = Vec::new();
        file.take(MAX + 1).read_to_end(&mut data).ok()?;
        (data.len() as u64 <= MAX).then_some(data)
    }
    #[cfg(windows)]
    windows::preview_bytes(root, relative, MAX)
}
pub fn child(parent: &Path, name: &str) -> anyhow::Result<PathBuf> {
    let name = name.trim();
    ensure!(
        !name.is_empty()
            && name != "."
            && name != ".."
            && !name.contains('/')
            && !(cfg!(windows) && name.contains(['\\', ':']))
            && !name.chars().any(char::is_control),
        "Enter a single file or folder name"
    );
    Ok(parent.join(name))
}
pub fn create(path: &Path, folder: bool) -> anyhow::Result<()> {
    if folder {
        fs::create_dir(path)?
    } else {
        let bytes = if notebook(path) {
            Book::default().encode(false)?
        } else {
            vec![]
        };
        axon_notebook::create_new(path, &bytes)?;
    }
    Ok(())
}
pub fn relocate(from: &Path, to: &Path) -> anyhow::Result<()> {
    ensure!(!to.starts_with(from), "Choose another destination");
    #[cfg(unix)]
    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)
        .context("Cannot move item without replacing a destination")?;
    #[cfg(windows)]
    windows::relocate(from, to)?;
    Ok(())
}
fn copy_inside(from: &Path, to: &Path, depth: usize) -> anyhow::Result<()> {
    ensure!(depth <= 80, "Folder is nested too deeply");
    let meta = fs::symlink_metadata(from)?;
    if meta.is_file() {
        fs::copy(from, to)?;
    } else if meta.is_dir() {
        fs::create_dir(to)?;
        for child in fs::read_dir(from)? {
            let child = child?;
            copy_inside(&child.path(), &to.join(child.file_name()), depth + 1)?
        }
        fs::set_permissions(to, meta.permissions())?;
    } else {
        anyhow::bail!("Skipping links and special files • copy cancelled")
    }
    Ok(())
}
pub fn copy(from: &Path, to: &Path) -> anyhow::Result<()> {
    ensure!(
        !to.starts_with(from),
        "Can't copy into the same location or a descendant"
    );
    let tmp = tempfile::Builder::new()
        .prefix(".axon-copy-")
        .tempdir_in(to.parent().unwrap())?;
    let staged = tmp.path().join("item");
    copy_inside(from, &staged, 0)?;
    relocate(&staged, to)
}
#[cfg(target_os = "macos")]
pub fn trash(path: &Path) -> anyhow::Result<()> {
    use objc2_foundation::{NSFileManager, NSURL};
    let url = NSURL::from_file_path(path).context("Invalid file URL for Trash")?;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| anyhow::anyhow!("Cannot move to Trash: {error}"))
}

#[cfg(not(target_os = "macos"))]
pub fn trash(path: &Path) -> anyhow::Result<()> {
    let res = std::process::Command::new("gio")
        .arg("trash")
        .arg("--")
        .arg(path)
        .output()
        .context("Install gio for trash support")?;
    ensure!(
        res.status.success(),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );
    Ok(())
}
pub fn entries(dir: &Path, hidden: bool) -> std::io::Result<Vec<(PathBuf, bool, bool)>> {
    let mut items = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        if !hidden && entry.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let Ok(ty) = entry.file_type() else { continue };
        items.push((entry.path(), ty.is_dir(), ty.is_symlink()));
    }
    items.sort_by_cached_key(|(path, dir, _)| {
        (
            !*dir,
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase(),
        )
    });
    Ok(items)
}
#[derive(Clone, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub depth: usize,
    pub folder: bool,
    pub link: bool,
    pub error: bool,
}
pub fn visible(roots: Vec<PathBuf>, expanded: HashSet<PathBuf>, hidden: bool) -> Vec<Entry> {
    let mut stack: Vec<_> = roots
        .into_iter()
        .rev()
        .map(|path| (path, true, false, 0))
        .collect();
    let mut rows = Vec::new();
    while let Some((path, folder, link, depth)) = stack.pop() {
        let mut error = false;
        if folder && expanded.contains(&path) {
            match entries(&path, hidden) {
                Ok(children) => stack.extend(
                    children
                        .into_iter()
                        .rev()
                        .map(|(p, d, l)| (p, d, l, depth + 1)),
                ),
                Err(_) => error = true,
            }
        }
        rows.push(Entry {
            path,
            depth,
            folder,
            link,
            error,
        });
    }
    rows
}
#[cfg(test)]
mod tests {
    use super::{child, copy, create, fs, read_document, relocate, text_bytes, visible};
    #[cfg(target_os = "macos")]
    #[test]
    fn mac_document_uses_the_project_root_but_keeps_the_leaf_symlink() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("café");
        fs::create_dir(&folder).unwrap();
        let alias = tmp.path().join("alias");
        symlink(&folder, &alias).unwrap();
        fs::write(folder.join("target"), b"original").unwrap();
        symlink("target", folder.join("note")).unwrap();
        let canonical = folder.canonicalize().unwrap();
        let note = super::document_path(alias.join("note"), &[]).unwrap();
        assert_eq!(note, canonical.join("note"));
        assert!(axon_notebook::atomic(&note, b"new", None).is_err());
        assert_eq!(fs::read(folder.join("target")).unwrap(), b"original");
    }
    #[cfg(windows)]
    #[test]
    fn picker_and_explorer_share_a_document_key() {
        let root = std::path::PathBuf::from(r"\\?\C:\café");
        let roots = [root.clone()];
        let file = root.join("demo.ipynb");
        let picker = std::path::PathBuf::from(r"C:\café\demo.ipynb");
        assert_eq!(super::document_path(picker, &roots).unwrap(), file);
        assert_eq!(super::document_path(file.clone(), &roots).unwrap(), file);
    }

    #[test]
    fn tree_and_safe_operations() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_owned();
        let dir = root.join("data");
        create(&dir, true).unwrap();
        let book = dir.join("run.ipynb");
        create(&book, false).unwrap();
        assert!(read_document(&book).is_ok());
        assert!(create(&book, false).is_err());
        assert!(child(&dir, "../outside").is_err());
        #[cfg(windows)]
        for name in [r"..\outside", r"C:\elsewhere", "file.txt:stream"] {
            assert!(child(&dir, name).is_err());
        }
        fs::write(dir.join(".secret"), "skip").unwrap();
        fs::write(root.join("train.py"), "loss = 7\r\n").unwrap();
        let rows = visible(
            vec![root.clone()],
            [root.clone(), dir.clone()].into(),
            false,
        );
        assert_eq!(
            rows.iter().map(|e| e.depth).collect::<Vec<_>>(),
            vec![0, 1, 2, 1]
        );
        let (b, raw) = read_document(&root.join("train.py")).unwrap();
        assert_eq!(text_bytes(&b, Some(&raw)), raw);
        assert!(copy(&dir, &dir.join("invalid")).is_err());
        let other = root.join("backup");
        copy(&dir, &other).unwrap();
        assert!(other.join("run.ipynb").exists());
        assert!(relocate(&dir, &other).is_err());
        assert!(book.exists());
        relocate(&dir, &root.join("new")).unwrap();
        assert!(root.join("new/run.ipynb").exists());
    }
    #[test]
    fn preview_images_stay_under_the_document_directory() {
        use super::preview_bytes;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("docs");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("plot.png"), b"data").unwrap();
        fs::create_dir(root.join("figures")).unwrap();
        fs::write(root.join("figures/chart.png"), b"chart").unwrap();
        fs::write(tmp.path().join("outside.png"), b"outside").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(tmp.path(), root.join("link")).unwrap();
            std::os::unix::fs::symlink("../outside.png", root.join("leaf")).unwrap();
            assert!(preview_bytes(&root, "leaf".as_ref()).is_none());
        }
        #[cfg(windows)]
        {
            let status = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(root.join("link"))
                .arg(tmp.path())
                .status()
                .unwrap();
            assert!(status.success());
        }
        assert_eq!(
            preview_bytes(&root, "./plot.png".as_ref()).unwrap(),
            b"data"
        );
        assert_eq!(
            preview_bytes(&root, "figures/chart.png".as_ref()).unwrap(),
            b"chart"
        );
        for path in [
            "../outside.png",
            "figures/../../outside.png",
            "link/outside.png",
            ".",
        ] {
            assert!(preview_bytes(&root, path.as_ref()).is_none());
        }
        assert!(preview_bytes(&root, &tmp.path().join("outside.png")).is_none());
    }
    #[test]
    fn binary_and_links_are_not_followed() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path();
        fs::write(p.join("binary"), [1, 0, 255]).unwrap();
        assert!(read_document(&p.join("binary")).is_err());
        #[cfg(unix)]
        std::os::unix::fs::symlink(p, p.join("loop")).unwrap();
        #[cfg(windows)]
        {
            let status = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(p.join("loop"))
                .arg(p)
                .status()
                .unwrap();
            assert!(status.success());
        }
        assert_eq!(
            visible(vec![p.into()], [p.into(), p.join("loop")].into(), true).len(),
            3
        );
        assert!(copy(&p.join("loop"), &p.join("new")).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn preview_rejects_windows_directory_symlink() {
        use super::preview_bytes;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("docs");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("plot.png"), b"data").unwrap();
        fs::write(tmp.path().join("outside.png"), b"outside").unwrap();
        std::os::windows::fs::symlink_dir(tmp.path(), root.join("link")).unwrap();
        assert_eq!(
            preview_bytes(&root, "./plot.png".as_ref()).unwrap(),
            b"data"
        );
        for path in ["../outside.png", "link/outside.png", "link", "."] {
            assert!(preview_bytes(&root, path.as_ref()).is_none());
        }
    }

    #[cfg(windows)]
    fn long_path(base: &std::path::Path, segments: usize) -> std::path::PathBuf {
        let mut path = base.to_owned();
        for index in 0..segments {
            path.push(format!(
                "segment_{index:02}_abcdefghijklmnopqrstuvwxyz0123456789"
            ));
        }
        path
    }

    #[cfg(windows)]
    #[test]
    fn preview_bytes_supports_paths_over_260_characters() {
        use super::preview_bytes;
        use std::path::Path;
        let tmp = tempfile::tempdir().unwrap();
        let root = long_path(tmp.path(), 5);
        assert!(root.as_os_str().len() > 260);
        fs::create_dir_all(&root).unwrap();
        let relative_dir = long_path(Path::new(""), 6);
        let relative = relative_dir.join("plot.png");
        assert!(relative.as_os_str().len() > 260);
        let dir = root.join(&relative_dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("plot.png"), b"data").unwrap();
        assert_eq!(preview_bytes(&root, &relative).unwrap(), b"data");
    }

    #[cfg(windows)]
    #[test]
    fn relocate_supports_paths_over_260_characters() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = long_path(tmp.path(), 5);
        fs::create_dir_all(&dir).unwrap();
        let from = dir.join("source_filename_abcdefghijklmnopqrstuvwxyz.txt");
        let to = dir.join("target_filename_abcdefghijklmnopqrstuvwxyz.txt");
        assert!(from.as_os_str().len() > 260);
        assert!(to.as_os_str().len() > 260);
        fs::write(&from, b"source").unwrap();
        relocate(&from, &to).unwrap();
        assert!(!from.exists());
        assert_eq!(fs::read(&to).unwrap(), b"source");
    }

    #[cfg(windows)]
    #[test]
    fn preview_rejects_windows_colon_components() {
        use super::preview_bytes;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("docs");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("plot.png"), b"data").unwrap();
        fs::write(root.join("plot.png:stream"), b"hidden").unwrap();
        assert_eq!(
            preview_bytes(&root, "./plot.png".as_ref()).unwrap(),
            b"data"
        );
        assert!(preview_bytes(&root, "plot.png:stream".as_ref()).is_none());
        assert!(preview_bytes(&root, "dir:stream/plot.png".as_ref()).is_none());
    }

    #[test]
    fn move_and_copy_never_replace_an_existing_destination() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let from = root.join("source");
        let to = root.join("target");
        fs::write(&from, b"source").unwrap();
        fs::write(&to, b"destination").unwrap();
        assert!(relocate(&from, &to).is_err());
        assert_eq!(fs::read(&from).unwrap(), b"source");
        assert_eq!(fs::read(&to).unwrap(), b"destination");
        assert!(copy(&from, &to).is_err());
        assert_eq!(fs::read(&from).unwrap(), b"source");
        assert_eq!(fs::read(&to).unwrap(), b"destination");
    }
}
