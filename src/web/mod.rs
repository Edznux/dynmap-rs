pub mod api;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use tokio::sync::Mutex;
use tower_http::cors::CorsLayer;
use tracing::info;

use self::api::{get_players, get_worlds, AppState, PlayerCache};
use crate::world::DimensionInfo;

const INDEX_HTML: &str = include_str!("static/index.html");

pub fn render_index_html(worlds_endpoint: &str, players_endpoint: Option<&str>) -> String {
    INDEX_HTML
        .replace("__WORLDS_ENDPOINT__", worlds_endpoint)
        .replace("__PLAYERS_ENDPOINT__", players_endpoint.unwrap_or(""))
        .replace(
            "__PLAYERS_ENABLED__",
            if players_endpoint.is_some() {
                "true"
            } else {
                "false"
            },
        )
}

pub fn create_router(
    world_path: PathBuf,
    tile_cache_dir: PathBuf,
    dimensions: Vec<DimensionInfo>,
) -> Router {
    let state = AppState {
        world_path,
        tile_cache_dir,
        dimensions,
        player_cache: Arc::new(Mutex::new(PlayerCache {
            players: Vec::new(),
            last_update: Instant::now() - std::time::Duration::from_secs(60),
        })),
    };

    Router::new()
        .route("/", get(index))
        .route("/tiles/{dim}/{zoom}/{x}/{z}", get(serve_tile))
        .route("/api/players", get(get_players))
        .route("/api/worlds", get(get_worlds))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn index() -> Html<String> {
    Html(render_index_html("/api/worlds", Some("/api/players")))
}

async fn serve_tile(
    State(state): State<AppState>,
    Path((dim, zoom, x, z)): Path<(String, i32, i32, i32)>,
) -> Response {
    let tile_path = if zoom == 0 {
        state
            .tile_cache_dir
            .join(&dim)
            .join(format!("r.{x}.{z}.png"))
    } else {
        state
            .tile_cache_dir
            .join(&dim)
            .join(format!("z{zoom}"))
            .join(format!("r.{x}.{z}.png"))
    };

    match tokio::fs::read(&tile_path).await {
        Ok(data) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "public, max-age=30"),
            ],
            data,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

pub async fn start_server(
    world_path: PathBuf,
    tile_cache_dir: PathBuf,
    dimensions: Vec<DimensionInfo>,
    bind_addr: &str,
) -> std::io::Result<()> {
    let app = create_router(world_path, tile_cache_dir, dimensions);
    let listener = tokio::net::TcpListener::bind(bind_addr).await?;
    info!("web server listening on http://{bind_addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
