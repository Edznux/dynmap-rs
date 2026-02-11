use std::io::{self, Read};
use std::path::Path;

use ahash::AHashMap;
use tracing::{debug, info, warn};

/// Extract block colors from .jar files (mod and vanilla assets).
///
/// Scans each .jar for `assets/<modid>/textures/block/*.png` and computes
/// the average RGBA color of each texture.
pub fn extract_colors_from_jars(jars_dir: &Path) -> AHashMap<String, [u8; 4]> {
    let mut colors = AHashMap::new();

    let entries: Vec<_> = match std::fs::read_dir(jars_dir) {
        Ok(entries) => entries.filter_map(|e| e.ok()).collect(),
        Err(e) => {
            warn!("could not read jars directory {}: {}", jars_dir.display(), e);
            return colors;
        }
    };

    for entry in &entries {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jar") {
            continue;
        }
        if let Err(e) = extract_from_jar(&path, &mut colors) {
            debug!("skipping jar {}: {}", path.display(), e);
        }
    }

    info!("extracted {} block colors from {} jar files", colors.len(), entries.len());
    colors
}

fn extract_from_jar(
    jar_path: &Path,
    colors: &mut AHashMap<String, [u8; 4]>,
) -> io::Result<()> {
    let file = std::fs::File::open(jar_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        let name = entry.name().to_string();

        // Match assets/<modid>/textures/block/<name>.png or textures/blocks/<name>.png
        let block_name = parse_texture_path(&name);
        if let Some(block_name) = block_name {
            let mut data = Vec::new();
            if entry.read_to_end(&mut data).is_ok() {
                if let Some(color) = average_png_color(&data) {
                    colors.insert(block_name, color);
                }
            }
        }
    }

    Ok(())
}

/// Parse a texture path like `assets/minecraft/textures/block/stone.png`
/// into a block name like `minecraft:stone`.
fn parse_texture_path(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");

    // Pattern: assets/<namespace>/textures/block/<name>.png
    // Also handle: assets/<namespace>/textures/blocks/<name>.png
    if !path.starts_with("assets/") || !path.ends_with(".png") {
        return None;
    }

    let rest = &path["assets/".len()..];
    let slash = rest.find('/')?;
    let namespace = &rest[..slash];
    let after_ns = &rest[slash + 1..];

    let block_part = if let Some(rest) = after_ns.strip_prefix("textures/block/") {
        rest
    } else if let Some(rest) = after_ns.strip_prefix("textures/blocks/") {
        rest
    } else {
        return None;
    };

    // Remove .png extension
    let block_name = block_part.strip_suffix(".png")?;

    // Skip subdirectories (we only want top-level block textures)
    if block_name.contains('/') {
        return None;
    }

    Some(format!("{namespace}:{block_name}"))
}

/// Compute the average RGBA color of a PNG image, weighted by alpha.
fn average_png_color(data: &[u8]) -> Option<[u8; 4]> {
    let decoder = png::Decoder::new(std::io::Cursor::new(data));
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    let width = info.width as u64;
    let height = info.height as u64;
    let color_type = info.color_type;
    let bit_depth = info.bit_depth;

    if bit_depth != png::BitDepth::Eight {
        return None;
    }

    let mut img_data = vec![0u8; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut img_data).ok()?;
    let img_data = &img_data[..frame.buffer_size()];

    let mut r_sum: u64 = 0;
    let mut g_sum: u64 = 0;
    let mut b_sum: u64 = 0;
    let mut a_sum: u64 = 0;
    let mut weight: u64 = 0;

    match color_type {
        png::ColorType::Rgba => {
            for pixel in img_data.chunks_exact(4) {
                let (r, g, b, a) = (pixel[0], pixel[1], pixel[2], pixel[3]);
                if a == 0 {
                    continue;
                }
                let w = a as u64;
                r_sum += r as u64 * w;
                g_sum += g as u64 * w;
                b_sum += b as u64 * w;
                a_sum += a as u64;
                weight += w;
            }
        }
        png::ColorType::Rgb => {
            for pixel in img_data.chunks_exact(3) {
                let (r, g, b) = (pixel[0], pixel[1], pixel[2]);
                r_sum += r as u64 * 255;
                g_sum += g as u64 * 255;
                b_sum += b as u64 * 255;
                a_sum += 255;
                weight += 255;
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for pixel in img_data.chunks_exact(2) {
                let (gray, a) = (pixel[0], pixel[1]);
                if a == 0 {
                    continue;
                }
                let w = a as u64;
                r_sum += gray as u64 * w;
                g_sum += gray as u64 * w;
                b_sum += gray as u64 * w;
                a_sum += a as u64;
                weight += w;
            }
        }
        png::ColorType::Grayscale => {
            for &gray in img_data {
                r_sum += gray as u64 * 255;
                g_sum += gray as u64 * 255;
                b_sum += gray as u64 * 255;
                a_sum += 255;
                weight += 255;
            }
        }
        _ => return None,
    }

    if weight == 0 {
        return None;
    }

    Some([
        (r_sum / weight) as u8,
        (g_sum / weight) as u8,
        (b_sum / weight) as u8,
        (a_sum / (width * height)).max(1) as u8,
    ])
}

/// Load cached color map or extract from jars.
pub fn load_or_extract(
    cache_path: &Path,
    jars_dirs: &[&Path],
) -> AHashMap<String, [u8; 4]> {
    // Try loading from cache
    if let Ok(data) = std::fs::read_to_string(cache_path) {
        if let Ok(cached) = serde_json::from_str::<AHashMap<String, [u8; 4]>>(&data) {
            info!("loaded {} cached block colors", cached.len());
            return cached;
        }
    }

    // Extract from all jar directories
    let mut colors = AHashMap::new();
    for dir in jars_dirs {
        let extracted = extract_colors_from_jars(dir);
        for (k, v) in extracted {
            colors.insert(k, v);
        }
    }

    // Cache results
    if !colors.is_empty() {
        if let Some(parent) = cache_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string(&colors) {
            let _ = std::fs::write(cache_path, json);
        }
    }

    colors
}
