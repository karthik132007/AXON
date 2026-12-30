use super::*;
use sha2::{Digest, Sha256};
use std::{io::Write, process::Stdio, sync::LazyLock};
static MATH: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"(?s)\x60\x60\x60.*?\x60\x60\x60|~~~.*?~~~|\x60[^\x60\n]*\x60|\\\$|\$\$(.{1,1024}?)\$\$|\$\[(.{1,1024}?)\]\$|\$([^\n$]{1,1024})\$|\\\[(.{1,1024}?)\\\]|\\\((.{1,1024}?)\\\)",
    )
    .unwrap()
});
// Only store versioned digests and bounded PNG previews. The cache can be
// removed at any time without touching notebook sources or saved outputs.
const CACHE_LIMIT: u64 = 4 * 1024 * 1024;
fn cache_path() -> PathBuf {
    home().join("equations-v2.json")
}
fn digest(value: &str) -> String {
    base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        Sha256::digest(value.as_bytes()),
    )
}
fn load_cache(path: &Path) -> HashMap<String, String> {
    if fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= CACHE_LIMIT) {
        return fs::read(path)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
    }
    HashMap::new()
}
fn save_cache(path: &Path, rendered: &HashMap<String, String>) {
    let mut entries = load_cache(path);
    for (value, png) in rendered {
        if png.len() < 256 * 1024 {
            entries.insert(digest(value), png.clone());
        }
    }
    let mut size: usize = entries
        .iter()
        .map(|(key, value)| key.len() + value.len() + 8)
        .sum();
    entries.retain(|_, png| {
        if size < CACHE_LIMIT as usize {
            return true;
        }
        size = size.saturating_sub(png.len());
        false
    });
    if let Ok(bytes) = serde_json::to_vec(&entries)
        && bytes.len() as u64 <= CACHE_LIMIT
    {
        let _ = atomic(path, &bytes, None);
    }
}
fn render(values: &[String]) -> anyhow::Result<HashMap<String, Arc<Image>>> {
    let dir = tempfile::tempdir()?;
    let mut child = kernel::bridge_command()?
        .args(["-I", "-c", include_str!("../python/math_render.py")])
        .current_dir(dir.path())
        .env("MPLCONFIGDIR", dir.path())
        .env("MPLBACKEND", "Agg")
        .env("OPENBLAS_NUM_THREADS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(values)?)?;
    let out = child.wait_with_output()?;
    let json: HashMap<String, String> = serde_json::from_slice(&out.stdout)?;
    if !json.is_empty() {
        save_cache(&cache_path(), &json);
    }
    Ok(json
        .into_iter()
        .filter_map(|(k, v)| Some((k, rich::decode_raster(&v, ImageFormat::Png)?)))
        .collect())
}
#[derive(Default)]
pub struct Math {
    cache: HashMap<String, Option<Arc<Image>>>,
    pending: Vec<String>,
    loading: HashSet<String>,
    busy: bool,
    saved: HashMap<String, String>,
    pub revision: usize,
}
impl Math {
    pub fn open() -> Self {
        Self {
            saved: load_cache(&cache_path()),
            ..Self::default()
        }
    }
    pub fn prepare(&mut self, text: &str) -> (String, HashMap<String, Arc<Image>>) {
        let mut images = HashMap::new();
        if !text.contains(['$', '\\']) {
            return (text.to_owned(), images);
        }
        let updated = MATH.replace_all(text, |c: &regex::Captures| {
            let Some(formula) = c.iter().skip(1).flatten().next() else {
                return c[0].to_string();
            };
            // Normalize the three block delimiters to one cache key. The
            // same TeX in a sentence needs different fractions and padding.
            let display = c[0].starts_with("$$") || c[0].starts_with(r"\[") || c[0].starts_with("$[");
            let tex = formula.as_str().trim();
            let block = display.then(|| format!("$${tex}$$"));
            let value = block.as_deref().unwrap_or(tex);
            if self.cache.len() < 512 && !self.cache.contains_key(value) {
                let saved = if self.saved.is_empty() {
                    None
                } else {
                    self.saved
                        .remove(&digest(value))
                        .and_then(|png| rich::decode_raster(&png, ImageFormat::Png))
                };
                if saved.is_none() {
                    self.loading.insert(value.into());
                    self.pending.push(value.into());
                }
                self.cache.insert(value.into(), saved);
            }
            let content = if let Some(Some(img)) = self.cache.get(value) {
                // MathText renders at 2× resolution. GPUI's native Markdown
                // parser honors image dimensions and vertical alignment. Only
                // generated URLs and numbers go into these tags, never TeX.
                let Ok(size) = imagesize::blob_size(&img.bytes) else {
                    return c[0].to_owned();
                };
                let width = size.width.div_ceil(2);
                let height = size.height.div_ceil(2);
                let url = format!("axon://equation/{}", images.len());
                images.insert(url.clone(), img.clone());
                format!(r#"<img src="{url}" alt="Equation" width="{width}" height="{height}" align="middle">"#)
            } else if self.loading.contains(value) {
                // Avoid flashing a block of raw TeX while the first raster is built.
                "⋯".to_owned()
            } else {
                return c[0].to_owned();
            };
            if display {
                format!("\n\n<p align=\"center\">{content}</p>\n\n")
            } else {
                content
            }
        });
        (updated.into_owned(), images)
    }
}
impl Axon {
    pub fn math(&mut self, cx: &mut Context<Self>) {
        if self.math.busy || self.math.pending.is_empty() {
            return;
        }
        self.math.busy = true;
        cx.spawn(async move |weak, cx| {
            let Ok(values) = weak.update(cx, |s, _| {
                let n = s.math.pending.len().min(64);
                s.math.pending.drain(..n).collect::<Vec<_>>()
            }) else {
                return;
            };
            let (values, result) = cx
                .background_executor()
                .spawn(async move {
                    let result = render(&values);
                    (values, result)
                })
                .await;
            let _ = weak.update(cx, |s, cx| {
                s.math.busy = false;
                for value in values {
                    s.math.loading.remove(&value);
                }
                if let Ok(images) = result {
                    for (key, image) in images {
                        s.math.cache.insert(key, Some(image));
                    }
                }
                s.math.revision += 1;
                for tab in &mut s.tabs {
                    tab.list.remeasure();
                }
                cx.notify();
                s.math(cx)
            });
        })
        .detach()
    }
}

#[cfg(test)]
mod tests {
    use super::Math;

    #[test]
    fn warm_cache_skips_the_renderer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.json");
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
        super::save_cache(&path, &[(String::from("x"), png.to_owned())].into());
        let mut math = Math {
            saved: super::load_cache(&path),
            ..Default::default()
        };
        assert_eq!(math.prepare("$x$").1.len(), 1);
        assert!(math.pending.is_empty());
        math.prepare("$y$");
        assert_eq!(math.pending, ["y"]);
    }
    #[test]
    fn display_and_inline_layout_use_distinct_cached_tiles() {
        let mut math = Math::default();
        let text = r"Use $x$ or \(x\). $$ x $$ \[x\] $[x]$";
        let (loading, _) = math.prepare(text);
        assert_eq!(math.pending, ["x", "$$x$$"]);
        assert_eq!(loading.matches(r#"<p align="center">⋯</p>"#).count(), 3);
        // A 44 × 28 pixel raster occupies 22 × 14 logical pixels.
        let png = "iVBORw0KGgoAAAANSUhEUgAAACwAAAAcCAYAAAAa/l2sAAAAPElEQVR4nO3OQQ0AIRAAseP8e1408JgQklZB18zM95D/duCUcE24JlwTrgnXhGvCNeGacE24JlwTrgnXNk6nBDR+tYH1AAAAAElFTkSuQmCC";
        for value in math.cache.values_mut() {
            *value = super::rich::decode_raster(png, super::ImageFormat::Png);
        }
        let (preview, images) = math.prepare(text);
        assert_eq!(images.len(), 5);
        assert!(preview.starts_with("Use <img "));
        assert_eq!(preview.matches(r#"<p align="center"><img "#).count(), 3);
        assert_eq!(
            preview
                .matches(r#"width="22" height="14" align="middle""#)
                .count(),
            5
        );
    }

    #[test]
    fn preserves_code_and_escaped_dollars() {
        let mut math = Math::default();
        let text = "Price \\$5 and $x$.\n`$literal$`\n```py\n'$s$'\n```\n$[\ny\n]$\n\\[z\\]\n$$a$$";
        let (pending, _) = math.prepare(text);
        assert!(
            pending.contains("and ⋯.")
                && pending.contains("`$literal$`")
                && pending.contains("'$s$'")
        );
        math.loading.clear();
        assert_eq!(math.prepare(text).0, text);
        assert_eq!(math.pending, ["x", "$$y$$", "$$z$$", "$$a$$"]);
    }
}
