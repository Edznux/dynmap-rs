pub mod block;
pub mod chunk;
pub mod player;
pub mod region;

use std::io;
use std::path::{Path, PathBuf};

use crate::io::Io;

use self::region::Region;

/// Info about a discovered dimension.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DimensionInfo {
    pub name: String,
    pub path: PathBuf,
    pub region_count: usize,
}

/// Represents the world on disk.
pub struct World {
    pub path: PathBuf,
    pub dimensions: Vec<DimensionInfo>,
}

impl World {
    /// Discover a world and its dimensions.
    pub fn open<I: Io>(io: &I, path: &Path) -> io::Result<Self> {
        let path = path.to_path_buf();
        let mut dimensions = Vec::new();

        // Overworld: world/region/
        let overworld_region = path.join("region");
        if io.exists(&overworld_region) {
            let count = count_region_files(io, &overworld_region);
            if count > 0 {
                dimensions.push(DimensionInfo {
                    name: "overworld".to_string(),
                    path: path.clone(),
                    region_count: count,
                });
            }
        }

        // Nether: world/DIM-1/region/
        let nether_path = path.join("DIM-1");
        let nether_region = nether_path.join("region");
        if io.exists(&nether_region) {
            let count = count_region_files(io, &nether_region);
            if count > 0 {
                dimensions.push(DimensionInfo {
                    name: "the_nether".to_string(),
                    path: nether_path,
                    region_count: count,
                });
            }
        }

        // End: world/DIM1/region/
        let end_path = path.join("DIM1");
        let end_region = end_path.join("region");
        if io.exists(&end_region) {
            let count = count_region_files(io, &end_region);
            if count > 0 {
                dimensions.push(DimensionInfo {
                    name: "the_end".to_string(),
                    path: end_path,
                    region_count: count,
                });
            }
        }

        // Modded dimensions: world/dimensions/<namespace>/<name>/region/
        let dimensions_dir = path.join("dimensions");
        if io.exists(&dimensions_dir) {
            if let Ok(namespaces) = io.read_dir(&dimensions_dir) {
                for ns_path in namespaces {
                    if let Ok(meta) = io.metadata(&ns_path) {
                        if !meta.is_dir {
                            continue;
                        }
                    }
                    let ns_name = ns_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();

                    if let Ok(dim_dirs) = io.read_dir(&ns_path) {
                        for dim_path in dim_dirs {
                            if let Ok(meta) = io.metadata(&dim_path) {
                                if !meta.is_dir {
                                    continue;
                                }
                            }
                            let dim_name = dim_path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("")
                                .to_string();

                            let region_dir = dim_path.join("region");
                            if io.exists(&region_dir) {
                                let count = count_region_files(io, &region_dir);
                                if count > 0 {
                                    dimensions.push(DimensionInfo {
                                        name: format!("{ns_name}:{dim_name}"),
                                        path: dim_path,
                                        region_count: count,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(World { path, dimensions })
    }

    /// List all region file paths for a dimension.
    pub fn region_files<I: Io>(&self, io: &I, dimension: &str) -> io::Result<Vec<PathBuf>> {
        let dim = self
            .dimensions
            .iter()
            .find(|d| d.name == dimension)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("dimension {dimension} not found"),
                )
            })?;

        let region_dir = dim.path.join("region");
        let entries = io.read_dir(&region_dir)?;
        Ok(entries
            .into_iter()
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("mca"))
            .collect())
    }

    /// Load a single region file.
    pub fn load_region<I: Io>(&self, io: &I, path: &Path) -> io::Result<Region> {
        Region::load(io, path)
    }
}

fn count_region_files<I: Io>(io: &I, region_dir: &Path) -> usize {
    io.read_dir(region_dir)
        .map(|entries| {
            entries
                .iter()
                .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("mca"))
                .count()
        })
        .unwrap_or(0)
}
