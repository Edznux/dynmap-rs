use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::response::Json;
use serde::Serialize;

use crate::io::production::ProductionIo;
use crate::world::player::{load_players, PlayerInfo};
use crate::world::DimensionInfo;

#[derive(Clone)]
pub struct AppState {
    pub world_path: PathBuf,
    pub tile_cache_dir: PathBuf,
    pub dimensions: Vec<DimensionInfo>,
    pub player_cache: Arc<Mutex<PlayerCache>>,
}

pub struct PlayerCache {
    pub players: Vec<PlayerInfo>,
    pub last_update: Instant,
}

#[derive(Serialize)]
pub struct WorldsResponse {
    pub dimensions: Vec<DimensionInfo>,
}

pub async fn get_players(State(state): State<AppState>) -> Json<Vec<PlayerInfo>> {
    let mut cache = state.player_cache.lock().unwrap();

    // Refresh every 5 seconds
    if cache.last_update.elapsed() > Duration::from_secs(5) {
        let io = ProductionIo;
        cache.players = load_players(&io, &state.world_path);
        cache.last_update = Instant::now();
    }

    Json(cache.players.clone())
}

pub async fn get_worlds(State(state): State<AppState>) -> Json<WorldsResponse> {
    Json(WorldsResponse {
        dimensions: state.dimensions.clone(),
    })
}
