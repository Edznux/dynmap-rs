use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::response::Json;
use serde::Serialize;
use tokio::sync::Mutex;
use tracing::warn;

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
    let should_refresh = {
        let cache = state.player_cache.lock().await;
        cache.last_update.elapsed() > Duration::from_secs(5)
    };

    // Refresh every 5 seconds. Never hold the cache lock around blocking I/O.
    if should_refresh {
        let world_path = state.world_path.clone();
        match tokio::task::spawn_blocking(move || {
            let io = ProductionIo;
            load_players(&io, &world_path)
        })
        .await
        {
            Ok(players) => {
                let mut cache = state.player_cache.lock().await;
                if cache.last_update.elapsed() > Duration::from_secs(5) {
                    cache.players = players;
                    cache.last_update = Instant::now();
                }
            }
            Err(e) => warn!("failed to refresh player cache: {e}"),
        }
    }

    let players = {
        let cache = state.player_cache.lock().await;
        cache.players.clone()
    };
    Json(players)
}

pub async fn get_worlds(State(state): State<AppState>) -> Json<WorldsResponse> {
    Json(WorldsResponse {
        dimensions: state.dimensions.clone(),
    })
}
