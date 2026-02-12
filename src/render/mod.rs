pub mod colors;
pub mod pool;
pub mod textures;
pub mod tile;
pub mod zoom;

use std::path::PathBuf;
use std::time::Instant;

use tracing::info;

use crate::io::Io;
use crate::world::World;

use self::colors::BlockColors;
use self::pool::{filter_changed, render_dimension};

/// Top-level render coordinator.
pub struct RenderCoordinator {
    pub tile_cache_dir: PathBuf,
    pub colors: BlockColors,
}

impl RenderCoordinator {
    pub fn new(tile_cache_dir: PathBuf, colors: BlockColors) -> Self {
        Self {
            tile_cache_dir,
            colors,
        }
    }

    /// Render all dimensions, returning total tiles rendered.
    pub fn render_all<I: Io + 'static>(&self, io: &I, world: &World) -> usize {
        let start = Instant::now();
        let mut total = 0;

        for dim in &world.dimensions {
            info!("rendering dimension: {} ({} regions)", dim.name, dim.region_count);

            let region_files = match world.region_files(io, &dim.name) {
                Ok(f) => f,
                Err(e) => {
                    tracing::warn!("could not list regions for {}: {}", dim.name, e);
                    continue;
                }
            };

            let dim_dir = self.tile_cache_dir.join(&dim.name);
            let to_render = filter_changed(io, &region_files, &dim_dir);

            if to_render.is_empty() {
                info!("dimension {} is up to date", dim.name);
                continue;
            }

            info!("{} regions need rendering in {}", to_render.len(), dim.name);
            let count = render_dimension(io, &self.colors, &to_render, &dim_dir);
            total += count;

            info!("generating zoom pyramid for {}", dim.name);
            zoom::generate_zoom_levels(&dim_dir, -6);
        }

        let elapsed = start.elapsed();
        info!("rendered {total} tiles in {:.1}s", elapsed.as_secs_f64());
        total
    }

    /// Get the tile path for a given dimension and region.
    pub fn tile_path(&self, dimension: &str, region_x: i32, region_z: i32) -> PathBuf {
        self.tile_cache_dir
            .join(dimension)
            .join(format!("r.{region_x}.{region_z}.png"))
    }
}
