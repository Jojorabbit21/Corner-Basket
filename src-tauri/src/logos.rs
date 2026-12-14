// Team logos for the menu bar icon and the tray menu: downloaded once per team from ESPN,
// scaled down, and joined side by side when a game needs both teams.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Mutex;

use image::{imageops, ImageReader, Limits, RgbaImage};
use tauri::image::Image;

/// Pixel height of one logo (the menu bar shows icons at 18pt, so 36px covers Retina).
const SIZE: u32 = 36;
const GAP: u32 = 4;
/// Limits for a downloaded logo (ESPN's are 500×500 and well under 100 KB).
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_SIDE: u32 = 2048;

/// Download one logo; None if it fails, is too big, or was redirected off ESPN's image host.
async fn download(client: &reqwest::Client, url: &str) -> Option<RgbaImage> {
    let mut res = client.get(url).send().await.ok()?.error_for_status().ok()?;
    if !crate::espn::is_logo_url(res.url()) {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.ok()? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    decode(bytes)
}

/// Decode an image, refusing one whose dimensions are out of proportion.
fn decode(bytes: Vec<u8>) -> Option<RgbaImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    Some(reader.decode().ok()?.to_rgba8())
}

#[derive(Default)]
pub struct Logos {
    images: Mutex<HashMap<String, RgbaImage>>,
}

impl Logos {
    pub fn has(&self, abbr: &str) -> bool {
        self.images.lock().unwrap().contains_key(abbr)
    }

    /// Download the logos we don't have yet. `teams` is (abbreviation, logo URL).
    pub async fn fetch_missing(&self, client: &reqwest::Client, teams: Vec<(String, String)>) {
        for (abbr, url) in teams {
            if url.is_empty() || self.has(&abbr) {
                continue;
            }
            let Some(img) = download(client, &url).await else { continue };
            let small = imageops::resize(&img, SIZE, SIZE, imageops::FilterType::Lanczos3);
            self.images.lock().unwrap().insert(abbr, small);
        }
    }

    /// One team's logo as PNG bytes.
    pub fn png(&self, abbr: &str) -> Option<Vec<u8>> {
        let images = self.images.lock().unwrap();
        let img = images.get(abbr)?;
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).ok()?;
        Some(out.into_inner())
    }

    /// One image with the given teams' logos side by side; None if any of them is missing.
    pub fn strip(&self, abbrs: &[String]) -> Option<Image<'static>> {
        if abbrs.is_empty() {
            return None;
        }
        let images = self.images.lock().unwrap();
        let logos: Vec<&RgbaImage> = abbrs.iter().map(|a| images.get(a)).collect::<Option<_>>()?;
        let n = logos.len() as u32;
        let mut out = RgbaImage::new(n * SIZE + (n - 1) * GAP, SIZE);
        for (i, logo) in logos.iter().enumerate() {
            imageops::overlay(&mut out, *logo, (i as u32 * (SIZE + GAP)) as i64, 0);
        }
        let (w, h) = out.dimensions();
        Some(Image::new_owned(out.into_raw(), w, h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        RgbaImage::new(w, h).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn oversized_or_broken_images_are_refused() {
        assert!(decode(png(500, 500)).is_some());
        assert!(decode(png(MAX_SIDE + 1, 1)).is_none());
        assert!(decode(b"not an image".to_vec()).is_none());
    }
}
