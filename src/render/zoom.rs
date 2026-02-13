use std::collections::HashMap;
use std::path::Path;

use rayon::prelude::*;
use tracing::{info, warn};

/// Generate zoom pyramid levels from -1 down to `min_zoom`.
/// Each level composites 2x2 tiles from the level above into a single 512x512 tile.
pub fn generate_zoom_levels(output_dir: &Path, min_zoom: i32) {
    for zoom in (min_zoom..0).rev() {
        let parent_zoom = zoom + 1;

        // Determine source directory and list source tiles
        let source_tiles = if parent_zoom == 0 {
            list_base_tiles(output_dir)
        } else {
            let parent_dir = output_dir.join(format!("z{parent_zoom}"));
            list_base_tiles(&parent_dir)
        };

        if source_tiles.is_empty() {
            info!("zoom {zoom}: no source tiles from zoom {parent_zoom}, stopping");
            break;
        }

        // Group child tiles by parent coordinate: parent = (x.div_euclid(2), z.div_euclid(2))
        let mut groups: HashMap<(i32, i32), Vec<(i32, i32)>> = HashMap::new();
        for &(x, z) in &source_tiles {
            let px = x.div_euclid(2);
            let pz = z.div_euclid(2);
            groups.entry((px, pz)).or_default().push((x, z));
        }

        let zoom_dir = output_dir.join(format!("z{zoom}"));
        let _ = std::fs::create_dir_all(&zoom_dir);

        let parent_dir = if parent_zoom == 0 {
            output_dir.to_path_buf()
        } else {
            output_dir.join(format!("z{parent_zoom}"))
        };

        let groups_vec: Vec<_> = groups.into_iter().collect();
        let count = std::sync::atomic::AtomicUsize::new(0);
        let total = groups_vec.len();

        groups_vec.par_iter().for_each(|((px, pz), _children)| {
            if let Err(e) = composite_tile(&parent_dir, &zoom_dir, *px, *pz) {
                warn!("zoom {zoom}: failed to composite tile r.{px}.{pz}: {e}");
                return;
            }
            let c = count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if c.is_multiple_of(50) || c == total {
                info!("zoom {zoom}: composited {c}/{total} tiles");
            }
        });

        info!("zoom {zoom}: generated {total} tiles");
    }
}

/// List all r.{x}.{z}.png tiles in a directory, returning their (x, z) coordinates.
fn list_base_tiles(dir: &Path) -> Vec<(i32, i32)> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };

    let mut tiles = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(coords) = parse_tile_name(&name) {
            tiles.push(coords);
        }
    }
    tiles
}

/// Parse "r.{x}.{z}.png" into (x, z).
fn parse_tile_name(name: &str) -> Option<(i32, i32)> {
    let name = name.strip_prefix("r.")?;
    let name = name.strip_suffix(".png")?;
    let (x_str, z_str) = name.split_once('.')?;
    let x: i32 = x_str.parse().ok()?;
    let z: i32 = z_str.parse().ok()?;
    Some((x, z))
}

/// Composite 4 child tiles (from parent_dir) into a single 512x512 tile (in zoom_dir).
/// Children of parent (px, pz) are at coordinates:
///   TL = (2*px,   2*pz)
///   TR = (2*px+1, 2*pz)
///   BL = (2*px,   2*pz+1)
///   BR = (2*px+1, 2*pz+1)
fn composite_tile(
    parent_dir: &Path,
    zoom_dir: &Path,
    px: i32,
    pz: i32,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // 1024x1024 intermediate buffer (2x2 of 512x512)
    let mut composite = vec![0u8; 1024 * 1024 * 4];

    let children = [
        (2 * px, 2 * pz, 0, 0),         // TL
        (2 * px + 1, 2 * pz, 512, 0),   // TR
        (2 * px, 2 * pz + 1, 0, 512),   // BL
        (2 * px + 1, 2 * pz + 1, 512, 512), // BR
    ];

    let mut any_loaded = false;
    for (cx, cz, offset_x, offset_y) in children {
        let child_path = parent_dir.join(format!("r.{cx}.{cz}.png"));
        if let Ok(pixels) = load_png_rgba(&child_path) {
            any_loaded = true;
            // Copy 512x512 child into the composite at the given offset
            for row in 0..512usize {
                let src_start = row * 512 * 4;
                let dst_start = ((offset_y + row) * 1024 + offset_x) * 4;
                composite[dst_start..dst_start + 512 * 4]
                    .copy_from_slice(&pixels[src_start..src_start + 512 * 4]);
            }
        }
    }

    if !any_loaded {
        return Ok(());
    }

    // Box-filter downscale 1024x1024 → 512x512
    let mut downscaled = vec![0u8; 512 * 512 * 4];
    for dy in 0..512usize {
        for dx in 0..512usize {
            let sx = dx * 2;
            let sy = dy * 2;
            let mut r = 0u32;
            let mut g = 0u32;
            let mut b = 0u32;
            let mut a = 0u32;
            for oy in 0..2usize {
                for ox in 0..2usize {
                    let idx = ((sy + oy) * 1024 + (sx + ox)) * 4;
                    r += composite[idx] as u32;
                    g += composite[idx + 1] as u32;
                    b += composite[idx + 2] as u32;
                    a += composite[idx + 3] as u32;
                }
            }
            let dst = (dy * 512 + dx) * 4;
            downscaled[dst] = (r / 4) as u8;
            downscaled[dst + 1] = (g / 4) as u8;
            downscaled[dst + 2] = (b / 4) as u8;
            downscaled[dst + 3] = (a / 4) as u8;
        }
    }

    save_png(
        &zoom_dir.join(format!("r.{px}.{pz}.png")),
        &downscaled,
        512,
        512,
    )?;

    Ok(())
}

fn load_png_rgba(path: &Path) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let file = std::fs::File::open(path)?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf)?;

    if info.width != 512 || info.height != 512 {
        return Err(format!("unexpected tile size: {}x{}", info.width, info.height).into());
    }

    // Handle both RGB and RGBA
    match info.color_type {
        png::ColorType::Rgba => {
            buf.truncate(info.buffer_size());
            Ok(buf)
        }
        png::ColorType::Rgb => {
            let mut rgba = vec![0u8; 512 * 512 * 4];
            for i in 0..(512 * 512) {
                rgba[i * 4] = buf[i * 3];
                rgba[i * 4 + 1] = buf[i * 3 + 1];
                rgba[i * 4 + 2] = buf[i * 3 + 2];
                rgba[i * 4 + 3] = 255;
            }
            Ok(rgba)
        }
        other => Err(format!("unsupported color type: {:?}", other).into()),
    }
}

fn save_png(
    path: &Path,
    data: &[u8],
    width: u32,
    height: u32,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let file = std::fs::File::create(path)?;
    let w = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.set_filter(png::FilterType::Sub);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(data)?;
    Ok(())
}
