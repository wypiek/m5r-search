//! Small copies of pictures. They come through us, so that looking at results tells nobody that you are looking.

use crate::crawl::fetch::{Fetcher, Got};
use crate::text;
use anyhow::{Result, bail, ensure};
use image::{DynamicImage, ImageReader, Limits};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;
use tokio::sync::Semaphore;
use url::Url;

const MOST: usize = 12 << 20;
/// All small copies together. The oldest go first.
const SHELF: u64 = 1 << 30;
/// When to ask again for a picture that did not come.
const AGAIN: Duration = Duration::from_secs(20 * 3600);

pub struct Pictures {
    dir: PathBuf,
    fetcher: Fetcher,
    busy: Semaphore,
    size: Arc<AtomicU64>,
}

impl Pictures {
    pub fn new(dir: PathBuf, fetcher: Fetcher) -> Result<Self> {
        std::fs::create_dir_all(&dir)?;
        let size = std::fs::read_dir(&dir)?.flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
        Ok(Self { dir, fetcher, busy: Semaphore::new(12), size: Arc::new(AtomicU64::new(size)) })
    }

    /// A copy that is at most this wide.
    pub async fn get(&self, url: &str, wide: u32) -> Result<(Vec<u8>, &'static str)> {
        let wide = if wide <= 160 { 160 } else if wide <= 480 { 480 } else { 1200 };
        let path = self.dir.join(format!("{:016x}-{wide}", text::hash(url)));
        if let Ok(b) = tokio::fs::read(&path).await {
            if !b.is_empty() {
                return Ok((b.clone(), kind_of(&b)));
            }
            let since = tokio::fs::metadata(&path).await?.modified()?.elapsed().unwrap_or_default();
            ensure!(since > AGAIN, "it did not work the last time either");
        }
        let _slot = self.busy.acquire().await?;
        let made = self.make(url, wide).await;
        // What does not work is remembered too, as a file with nothing in it.
        let b = made.as_deref().unwrap_or(&[]);
        tokio::fs::write(&path, b).await?;
        if self.size.fetch_add(b.len() as u64, Relaxed) > SHELF {
            self.tidy();
        }
        made.map(|b| (b.clone(), kind_of(&b)))
    }

    async fn make(&self, url: &str, wide: u32) -> Result<Vec<u8>> {
        let mut url = Url::parse(url)?;
        for _ in 0..4 {
            match self.fetcher.get(&url, "image/webp,image/png,image/jpeg,image/*;q=0.5", "", "", MOST).await? {
                Got::Moved(to) => url = to,
                Got::Page { body, .. } => return tokio::task::spawn_blocking(move || shrink(&body, wide)).await?,
                _ => bail!("no picture there"),
            }
        }
        bail!("it keeps moving")
    }

    /// Throws out the older half.
    fn tidy(&self) {
        let (dir, size) = (self.dir.clone(), self.size.clone());
        std::thread::spawn(move || {
            let Ok(all) = std::fs::read_dir(dir) else { return };
            let mut all: Vec<_> = all.flatten().filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.metadata().ok()?.len(), f.path()))).collect();
            all.sort();
            let half = all.len() / 2;
            for (_, _, path) in &all[..half] {
                let _ = std::fs::remove_file(path);
            }
            size.store(all[half..].iter().map(|a| a.1).sum(), Relaxed);
        });
    }
}

fn shrink(body: &[u8], wide: u32) -> Result<Vec<u8>> {
    let mut reader = ImageReader::new(Cursor::new(body)).with_guessed_format()?;
    // A small file can say that it is a very big picture.
    let mut limits = Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    let big = reader.decode()?;
    ensure!(big.width() > 24 && big.height() > 24, "that is a dot, not a picture");
    let small = if big.width() > wide { big.resize(wide, wide * 3, image::imageops::FilterType::Triangle) } else { big };
    let mut out = Cursor::new(vec![]);
    if has_holes(&small) {
        small.write_to(&mut out, image::ImageFormat::Png)?;
    } else {
        small.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80))?;
    }
    Ok(out.into_inner())
}

fn has_holes(p: &DynamicImage) -> bool {
    p.color().has_alpha() && p.to_rgba8().pixels().any(|p| p.0[3] < 250)
}

fn kind_of(b: &[u8]) -> &'static str {
    if b.starts_with(b"\x89PNG") { "image/png" } else { "image/jpeg" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smaller_and_no_bigger_than_asked() {
        let mut png = Cursor::new(vec![]);
        DynamicImage::new_rgb8(900, 300).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let out = shrink(png.get_ref(), 480).unwrap();
        assert_eq!(kind_of(&out), "image/jpeg");
        let back = image::load_from_memory(&out).unwrap();
        assert_eq!((back.width(), back.height()), (480, 160));
        assert!(shrink(b"<svg onload=alert(1)>", 480).is_err());
    }
}
