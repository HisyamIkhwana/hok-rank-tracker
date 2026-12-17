use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use gpui::RenderImage;
use image::{load_from_memory_with_format, Frame, ImageFormat};
use smallvec::smallvec;

const SLUGS: [&str; 11] = [
    "bronze",
    "silver",
    "gold",
    "platinum",
    "diamond",
    "master",
    "grandmaster",
    "mythic",
        "epic",
        "legend",
        "peak",
];

static IMAGES: OnceLock<HashMap<String, Arc<RenderImage>>> = OnceLock::new();

pub fn badge_png(slug: &str) -> Option<&'static [u8]> {
    match slug {
        "bronze" => Some(include_bytes!("../assets/ranks/bronze.png")),
        "silver" => Some(include_bytes!("../assets/ranks/silver.png")),
        "gold" => Some(include_bytes!("../assets/ranks/gold.png")),
        "platinum" => Some(include_bytes!("../assets/ranks/platinum.png")),
        "diamond" => Some(include_bytes!("../assets/ranks/diamond.png")),
        "master" => Some(include_bytes!("../assets/ranks/master.png")),
        "grandmaster" => Some(include_bytes!("../assets/ranks/grandmaster.png")),
        "mythic" => Some(include_bytes!("../assets/ranks/mythic.png")),
        "epic" => Some(include_bytes!("../assets/ranks/epic.png")),
        "legend" => Some(include_bytes!("../assets/ranks/legend.png")),
        "peak" => Some(include_bytes!("../assets/ranks/peak.png")),
        _ => None,
    }
}

pub fn badge_image(slug: &str) -> Option<Arc<RenderImage>> {
    IMAGES
        .get_or_init(|| {
            SLUGS
                .iter()
                .filter_map(|slug| {
                    let bytes = badge_png(slug)?;
                    let dynamic = load_from_memory_with_format(bytes, ImageFormat::Png).ok()?;
                    // gpui::RenderImage expects BGRA byte order; the PNG decoder
                    // gives us RGBA, so swap the red and blue channels per pixel.
                    let mut data = dynamic.to_rgba8();
                    for pixel in data.chunks_exact_mut(4) {
                        pixel.swap(0, 2);
                    }
                    let frame = Frame::new(data);
                    Some((
                        (*slug).to_string(),
                        Arc::new(RenderImage::new(smallvec![frame])),
                    ))
                })
                .collect()
        })
        .get(slug)
        .cloned()
}
