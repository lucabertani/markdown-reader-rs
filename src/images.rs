use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

pub enum ImageEntry {
    Loading,
    Ready(TextureHandle),
    Failed(String),
}

struct LoadedImage {
    key: String,
    result: Result<ColorImage, String>,
}

pub struct ImageCache {
    entries: HashMap<String, ImageEntry>,
    tx: Sender<LoadedImage>,
    rx: Receiver<LoadedImage>,
}

impl Default for ImageCache {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            entries: HashMap::new(),
            tx,
            rx,
        }
    }
}

impl ImageCache {
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn poll(&mut self, ctx: &Context) {
        while let Ok(item) = self.rx.try_recv() {
            match item.result {
                Ok(img) => {
                    let handle = ctx.load_texture(
                        format!("md_img_{}", item.key),
                        img,
                        TextureOptions::LINEAR,
                    );
                    self.entries.insert(item.key, ImageEntry::Ready(handle));
                }
                Err(err) => {
                    self.entries.insert(item.key, ImageEntry::Failed(err));
                }
            }
        }
    }

    pub fn get_or_load(
        &mut self,
        ctx: &Context,
        url: &str,
        base_dir: Option<&Path>,
        allow_remote: bool,
    ) -> &ImageEntry {
        let is_remote = url.starts_with("http://") || url.starts_with("https://");
        if is_remote && !allow_remote {
            let key = format!("blocked:{url}");
            return self.entries.entry(key).or_insert_with(|| {
                ImageEntry::Failed("Immagini remote disattivate nelle impostazioni".to_string())
            });
        }

        let key = if is_remote {
            url.to_string()
        } else {
            let resolved = resolve_local_path(url, base_dir);
            resolved.to_string_lossy().to_string()
        };

        if !self.entries.contains_key(&key) {
            self.entries.insert(key.clone(), ImageEntry::Loading);
            let tx = self.tx.clone();
            let ctx_clone = ctx.clone();
            let key_clone = key.clone();
            let url_owned = url.to_string();
            let base_owned = base_dir.map(Path::to_path_buf);

            std::thread::spawn(move || {
                let result = if is_remote {
                    fetch_remote_image(&url_owned)
                } else {
                    let path = resolve_local_path(&url_owned, base_owned.as_deref());
                    load_local_image(&path)
                };
                let _ = tx.send(LoadedImage {
                    key: key_clone,
                    result,
                });
                ctx_clone.request_repaint();
            });
        }

        self.entries.get(&key).unwrap()
    }
}

fn resolve_local_path(url: &str, base_dir: Option<&Path>) -> PathBuf {
    let cleaned = url.strip_prefix("file://").unwrap_or(url);
    let p = PathBuf::from(cleaned);
    if p.is_absolute() {
        p
    } else if let Some(dir) = base_dir {
        dir.join(p)
    } else {
        p
    }
}

fn load_local_image(path: &Path) -> Result<ColorImage, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Immagine non trovata: {e}"))?;
    let is_svg = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    decode_bytes(&bytes, is_svg)
}

fn fetch_remote_image(url: &str) -> Result<ColorImage, String> {
    let resp = ureq::get(url)
        .timeout(std::time::Duration::from_secs(10))
        .call()
        .map_err(|e| format!("Download fallito: {e}"))?;
    let is_svg = resp
        .header("content-type")
        .is_some_and(|ct| ct.contains("svg"))
        || url.to_ascii_lowercase().ends_with(".svg");
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(15 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Lettura fallita: {e}"))?;
    decode_bytes(&bytes, is_svg)
}

fn decode_bytes(bytes: &[u8], is_svg: bool) -> Result<ColorImage, String> {
    if is_svg {
        return decode_svg(bytes);
    }
    let dyn_img =
        image::load_from_memory(bytes).map_err(|e| format!("Formato immagine non valido: {e}"))?;
    let rgba = dyn_img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

fn decode_svg(bytes: &[u8]) -> Result<ColorImage, String> {
    let opt = resvg::usvg::Options::default();
    let tree =
        resvg::usvg::Tree::from_data(bytes, &opt).map_err(|e| format!("SVG non valido: {e}"))?;
    let sz = tree.size().to_int_size();
    let w = sz.width().clamp(1, 2048);
    let h = sz.height().clamp(1, 2048);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| "Impossibile allocare bitmap SVG".to_string())?;
    let sx = w as f32 / tree.size().width().max(1.0);
    let sy = h as f32 / tree.size().height().max(1.0);
    let transform = resvg::tiny_skia::Transform::from_scale(sx, sy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(ColorImage::from_rgba_premultiplied(
        [w as usize, h as usize],
        pixmap.data(),
    ))
}
