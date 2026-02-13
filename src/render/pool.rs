use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use rayon::prelude::*;
use tracing::{info, warn};

use crate::io::Io;
use crate::world::region::Region;

use super::colors::BlockColors;
use super::tile::FlatRenderer;

/// Renders all regions for a dimension in parallel using rayon.
pub fn render_dimension<I: Io + 'static>(
    io: &I,
    colors: &BlockColors,
    region_files: &[PathBuf],
    output_dir: &Path,
) -> usize {
    let renderer = FlatRenderer::new(colors);

    let _ = std::fs::create_dir_all(output_dir);

    let rendered = std::sync::atomic::AtomicUsize::new(0);
    let total = region_files.len();

    let t_load = AtomicU64::new(0);
    let t_render = AtomicU64::new(0);
    let t_png = AtomicU64::new(0);

    region_files.par_iter().for_each(|region_path| {
        let t0 = Instant::now();
        let region = match Region::load(io, region_path) {
            Ok(r) => r,
            Err(e) => {
                warn!("failed to load region {}: {}", region_path.display(), e);
                return;
            }
        };
        let load_us = t0.elapsed().as_micros() as u64;

        let t1 = Instant::now();
        let buf = renderer.render_region(io, &region);
        let render_us = t1.elapsed().as_micros() as u64;

        let tile_name = format!("r.{}.{}.png", region.region_x, region.region_z);
        let tile_path = output_dir.join(&tile_name);

        let t2 = Instant::now();
        if let Err(e) = save_png(&tile_path, &buf, 512, 512) {
            warn!("failed to save tile {}: {}", tile_path.display(), e);
            return;
        }
        let png_us = t2.elapsed().as_micros() as u64;

        t_load.fetch_add(load_us, Ordering::Relaxed);
        t_render.fetch_add(render_us, Ordering::Relaxed);
        t_png.fetch_add(png_us, Ordering::Relaxed);

        let count = rendered.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if count.is_multiple_of(50) || count == total {
            info!("rendered {count}/{total} regions");
        }
    });

    let load_ms = t_load.load(Ordering::Relaxed) / 1000;
    let render_ms = t_render.load(Ordering::Relaxed) / 1000;
    let png_ms = t_png.load(Ordering::Relaxed) / 1000;
    let total_ms = load_ms + render_ms + png_ms;
    if total_ms == 0 {
        return rendered.load(std::sync::atomic::Ordering::Relaxed);
    }
    info!(
        "cpu-time breakdown: load={load_ms}ms ({:.0}%), render={render_ms}ms ({:.0}%), png={png_ms}ms ({:.0}%), total={total_ms}ms",
        load_ms as f64 / total_ms as f64 * 100.0,
        render_ms as f64 / total_ms as f64 * 100.0,
        png_ms as f64 / total_ms as f64 * 100.0,
    );

    let dp_ms = super::tile::T_DECOMPRESS_PARSE.load(Ordering::Relaxed) / 1000;
    let px_ms = super::tile::T_PIXEL_RENDER.load(Ordering::Relaxed) / 1000;
    info!(
        "  render sub-breakdown: decompress+parse={dp_ms}ms, pixel_render={px_ms}ms, shading={}ms",
        render_ms.saturating_sub(dp_ms + px_ms),
    );

    rendered.load(std::sync::atomic::Ordering::Relaxed)
}

/// Check if a region needs re-rendering by comparing mca timestamp to tile timestamp.
pub fn needs_render<I: Io>(io: &I, region_path: &Path, tile_path: &Path) -> bool {
    let region_meta = match io.metadata(region_path) {
        Ok(m) => m,
        Err(e) => {
            warn!(
                "could not read metadata for region {}: {}; forcing rerender",
                region_path.display(),
                e
            );
            return true;
        }
    };

    if !io.exists(tile_path) {
        return true;
    }

    let tile_meta = match io.metadata(tile_path) {
        Ok(m) => m,
        Err(_) => return true,
    };

    region_meta.modified > tile_meta.modified
}

/// Filter region files to only those that need re-rendering.
pub fn filter_changed<I: Io>(
    io: &I,
    region_files: &[PathBuf],
    output_dir: &Path,
) -> Vec<PathBuf> {
    region_files
        .iter()
        .filter(|region_path| {
            let stem = region_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            let tile_path = output_dir.join(format!("{stem}.png"));
            needs_render(io, region_path, &tile_path)
        })
        .cloned()
        .collect()
}

fn save_png(path: &Path, data: &[u8], width: u32, height: u32) -> std::io::Result<()> {
    let file = std::fs::File::create(path)?;
    let w = &mut std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.set_filter(png::FilterType::Sub);
    let mut writer = encoder
        .write_header()
        .map_err(std::io::Error::other)?;
    writer
        .write_image_data(data)
        .map_err(std::io::Error::other)
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::{Path, PathBuf};
    use std::time::SystemTime;

    use crate::io::{Clock, Decompress, FileMetadata, FileSystem, Io};

    use super::needs_render;

    struct MetadataErrorIo;

    impl FileSystem for MetadataErrorIo {
        fn read_file(&self, _path: &Path) -> io::Result<Vec<u8>> {
            Err(io::Error::new(io::ErrorKind::NotFound, "unused"))
        }

        fn read_dir(&self, _path: &Path) -> io::Result<Vec<PathBuf>> {
            Ok(Vec::new())
        }

        fn metadata(&self, path: &Path) -> io::Result<FileMetadata> {
            if path == Path::new("/world/region/r.0.0.mca") {
                Err(io::Error::new(io::ErrorKind::PermissionDenied, "no access"))
            } else {
                Ok(FileMetadata {
                    modified: SystemTime::UNIX_EPOCH,
                    len: 0,
                    is_dir: false,
                })
            }
        }

        fn exists(&self, _path: &Path) -> bool {
            true
        }
    }

    impl Clock for MetadataErrorIo {
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH
        }
    }

    impl Decompress for MetadataErrorIo {
        fn zlib_decompress(&self, _input: &[u8], _output: &mut Vec<u8>) -> io::Result<()> {
            Ok(())
        }

        fn gzip_decompress(&self, _input: &[u8], _output: &mut Vec<u8>) -> io::Result<()> {
            Ok(())
        }
    }

    impl Io for MetadataErrorIo {}

    #[test]
    fn needs_render_when_region_metadata_fails() {
        let io = MetadataErrorIo;
        assert!(needs_render(
            &io,
            Path::new("/world/region/r.0.0.mca"),
            Path::new("/cache/r.0.0.png")
        ));
    }
}
