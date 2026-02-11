use std::io;
use std::path::Path;

use serde::Serialize;

use crate::io::Io;
use crate::nbt;

#[derive(Debug, Clone, Serialize)]
pub struct PlayerInfo {
    pub uuid: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dimension: String,
}

impl PlayerInfo {
    pub fn parse(uuid: &str, data: &[u8]) -> io::Result<Self> {
        let (_name, root) = nbt::parse_nbt(data)?;

        let (x, y, z) = if let Some(pos) = root.get("Pos").and_then(|t| t.as_list()) {
            let x = pos.first().and_then(|t| t.as_double()).unwrap_or(0.0);
            let y = pos.get(1).and_then(|t| t.as_double()).unwrap_or(0.0);
            let z = pos.get(2).and_then(|t| t.as_double()).unwrap_or(0.0);
            (x, y, z)
        } else {
            (0.0, 0.0, 0.0)
        };

        let dimension = root
            .get("Dimension")
            .and_then(|t| t.as_string())
            .unwrap_or("minecraft:overworld")
            .to_string();

        Ok(PlayerInfo {
            uuid: uuid.to_string(),
            x,
            y,
            z,
            dimension,
        })
    }
}

/// Reads player data from playerdata/*.dat files.
pub fn load_players<I: Io>(io: &I, world_path: &Path) -> Vec<PlayerInfo> {
    let playerdata_dir = world_path.join("playerdata");
    let entries = match io.read_dir(&playerdata_dir) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };

    let mut players = Vec::new();
    for entry in entries {
        let ext = entry.extension().and_then(|e| e.to_str());
        if ext != Some("dat") {
            continue;
        }

        let uuid = entry
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        let compressed_data = match io.read_file(&entry) {
            Ok(d) => d,
            Err(_) => continue,
        };

        let mut data = Vec::new();
        if io.gzip_decompress(&compressed_data, &mut data).is_err() {
            continue;
        }

        match PlayerInfo::parse(&uuid, &data) {
            Ok(info) => players.push(info),
            Err(_) => continue,
        }
    }

    players
}
