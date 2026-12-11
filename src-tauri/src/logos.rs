// Team logos for the menu bar icon and the tray menu: downloaded once per team from ESPN,
// scaled down, and joined side by side when a game needs both teams.

use std::collections::HashMap;
use std::sync::Mutex;

use image::{imageops, RgbaImage};
use tauri::image::Image;

/// Pixel height of one logo (the menu bar shows icons at 18pt, so 36px covers Retina).
const SIZE: u32 = 36;
const GAP: u32 = 4;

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
            let Ok(res) = client.get(&url).send().await else { continue };
            let Ok(bytes) = res.bytes().await else { continue };
            let Ok(img) = image::load_from_memory(&bytes) else { continue };
            let small = imageops::resize(&img.to_rgba8(), SIZE, SIZE, imageops::FilterType::Lanczos3);
            self.images.lock().unwrap().insert(abbr, small);
        }
    }

    /// One team's logo as PNG bytes.
    pub fn png(&self, abbr: &str) -> Option<Vec<u8>> {
        let images = self.images.lock().unwrap();
        let img = images.get(abbr)?;
        let mut out = std::io::Cursor::new(Vec::new());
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
