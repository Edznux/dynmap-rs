use std::sync::atomic::{AtomicU64, Ordering};

use crate::io::Io;
use crate::world::chunk::Chunk;
use crate::world::region::Region;

use super::colors::BlockColors;

// Global accumulators for sub-render timing (decompress+parse vs pixel rendering)
pub static T_DECOMPRESS_PARSE: AtomicU64 = AtomicU64::new(0);
pub static T_PIXEL_RENDER: AtomicU64 = AtomicU64::new(0);

/// Flat top-down renderer: 1 pixel = 1 block at base zoom.
/// A tile at the base zoom level corresponds to one region (32x32 chunks = 512x512 blocks).
/// We scale this into 512x512 pixel tiles at base zoom.
///
/// Tile coordinates:
///   tile_x = region_x (at base zoom)
///   tile_z = region_z (at base zoom)
pub struct FlatRenderer<'a> {
    colors: &'a BlockColors,
}

impl<'a> FlatRenderer<'a> {
    pub fn new(colors: &'a BlockColors) -> Self {
        FlatRenderer { colors }
    }

    /// Render a single region into a 512x512 RGBA pixel buffer.
    /// Returns the buffer (512 * 512 * 4 bytes).
    pub fn render_region<I: Io>(
        &self,
        io: &I,
        region: &Region,
    ) -> Vec<u8> {
        let mut buf = vec![0u8; 512 * 512 * 4];
        let mut chunk_buf = Vec::with_capacity(32 * 1024);

        for cz in 0..32u32 {
            for cx in 0..32u32 {
                if !region.chunk_exists(cx as usize, cz as usize) {
                    continue;
                }
                let t0 = std::time::Instant::now();
                match region.decompress_chunk_into(io, cx as usize, cz as usize, &mut chunk_buf) {
                    Ok(true) => {}
                    _ => continue,
                }
                let chunk = match Chunk::parse(&chunk_buf) {
                    Ok(c) => c,
                    Err(_) => continue,
                };
                T_DECOMPRESS_PARSE.fetch_add(t0.elapsed().as_micros() as u64, Ordering::Relaxed);

                let t1 = std::time::Instant::now();
                self.render_chunk(&chunk, cx, cz, &mut buf);
                T_PIXEL_RENDER.fetch_add(t1.elapsed().as_micros() as u64, Ordering::Relaxed);
            }
        }

        // Apply height shading as a second pass
        self.apply_height_shading(&mut buf);

        buf
    }

    fn render_chunk(&self, chunk: &Chunk<'_>, chunk_cx: u32, chunk_cz: u32, buf: &mut [u8]) {
        for lz in 0..16u32 {
            for lx in 0..16u32 {
                let px = chunk_cx * 16 + lx;
                let pz = chunk_cz * 16 + lz;
                let pixel_idx = (pz * 512 + px) as usize * 4;

                if pixel_idx + 3 >= buf.len() {
                    continue;
                }

                let mut color = [0u8, 0, 0, 0];
                let mut found_water = false;

                if let Some((y, block)) = chunk.get_top_block(lx as usize, lz as usize) {
                    if block.is_water() {
                        found_water = true;
                        // Look for block below water
                        let mut bottom_y = y - 1;
                        while bottom_y > -64 {
                            if let Some(below) = chunk.get_block(lx as usize, bottom_y, lz as usize) {
                                if !below.is_water() && !below.is_air() {
                                    color = self.colors.get(below.name);
                                    break;
                                }
                            }
                            bottom_y -= 1;
                        }
                    } else {
                        color = self.colors.get(block.name);
                    }

                    // Store height in alpha temporarily for height shading
                    // We'll restore it in the shading pass
                    let alpha = color[3];

                    buf[pixel_idx] = color[0];
                    buf[pixel_idx + 1] = color[1];
                    buf[pixel_idx + 2] = color[2];
                    buf[pixel_idx + 3] = alpha;

                    if found_water {
                        // Blend water overlay
                        let wc = BlockColors::water_color();
                        let wa = wc[3] as u16;
                        let ia = 255 - wa;
                        buf[pixel_idx] = ((buf[pixel_idx] as u16 * ia + wc[0] as u16 * wa) / 255) as u8;
                        buf[pixel_idx + 1] = ((buf[pixel_idx + 1] as u16 * ia + wc[1] as u16 * wa) / 255) as u8;
                        buf[pixel_idx + 2] = ((buf[pixel_idx + 2] as u16 * ia + wc[2] as u16 * wa) / 255) as u8;
                        buf[pixel_idx + 3] = 255;
                    }
                }
            }
        }
    }

    fn apply_height_shading(&self, buf: &mut [u8]) {
        // Simple edge-detection shading: compare each pixel's brightness
        // with its neighbors to simulate depth.
        let w = 512usize;
        let h = 512usize;

        // Make a copy of the brightness values
        let mut brightness: Vec<u8> = vec![0; w * h];
        for (i, slot) in brightness.iter_mut().enumerate().take(w * h) {
            let idx = i * 4;
            if buf[idx + 3] > 0 {
                // Luminance approximation
                *slot = ((buf[idx] as u32 * 77
                    + buf[idx + 1] as u32 * 150
                    + buf[idx + 2] as u32 * 29) / 256) as u8;
            }
        }

        for z in 1..h {
            for x in 1..w {
                let idx = (z * w + x) * 4;
                if buf[idx + 3] == 0 {
                    continue;
                }

                let cur = brightness[z * w + x] as i32;
                let left = brightness[z * w + (x - 1)] as i32;
                let up = brightness[(z - 1) * w + x] as i32;

                // Directional shade: darken if lower than neighbors, lighten if higher
                // Integer-only: (diff * 77) >> 8 ≈ diff * 0.3
                let diff = (cur - left) + (cur - up);
                let shade = ((diff * 77) >> 8).clamp(-30, 30);

                buf[idx] = (buf[idx] as i32 + shade).clamp(0, 255) as u8;
                buf[idx + 1] = (buf[idx + 1] as i32 + shade).clamp(0, 255) as u8;
                buf[idx + 2] = (buf[idx + 2] as i32 + shade).clamp(0, 255) as u8;
            }
        }
    }
}
