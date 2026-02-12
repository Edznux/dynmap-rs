use std::path::PathBuf;

use clap::Parser;
use tracing::info;

use dynmaprs::io::production::ProductionIo;
use dynmaprs::render::colors::BlockColors;
use dynmaprs::render::textures;
use dynmaprs::render::RenderCoordinator;
use dynmaprs::world::World;

#[derive(Parser)]
#[command(name = "dynmaprs", about = "Minecraft map renderer and web server")]
struct Args {
    /// Path to the Minecraft world directory
    #[arg(short, long)]
    world: PathBuf,

    /// Directory for cached tiles
    #[arg(short, long, default_value = "tile_cache")]
    cache_dir: PathBuf,

    /// Web server bind address
    #[arg(short, long, default_value = "0.0.0.0:8080")]
    bind: String,

    /// Paths to directories containing .jar files for texture extraction
    #[arg(long)]
    assets_dir: Vec<PathBuf>,

    /// Only render tiles, don't start web server
    #[arg(long)]
    render_only: bool,

    /// Skip initial render, only serve existing tiles
    #[arg(long)]
    serve_only: bool,

    /// SFTP destination for uploading tiles (e.g., user@host:/var/www/map)
    #[arg(long)]
    upload: Option<String>,

    /// Number of concurrent SFTP upload workers
    #[arg(long, default_value = "10")]
    upload_workers: usize,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let args = Args::parse();
    let io = ProductionIo;

    info!("opening world at {}", args.world.display());
    let world = World::open(&io, &args.world)?;

    info!(
        "found {} dimensions: {}",
        world.dimensions.len(),
        world
            .dimensions
            .iter()
            .map(|d| format!("{} ({} regions)", d.name, d.region_count))
            .collect::<Vec<_>>()
            .join(", ")
    );

    // Build color table
    let mut colors = BlockColors::new();

    if !args.assets_dir.is_empty() {
        let cache_path = args.cache_dir.join("colors.json");
        let dirs: Vec<&std::path::Path> = args.assets_dir.iter().map(|p| p.as_path()).collect();
        let extracted = textures::load_or_extract(&cache_path, &dirs);
        info!("loaded {} texture-extracted colors", extracted.len());
        colors.merge_extracted(extracted);
    }

    let coordinator = RenderCoordinator::new(args.cache_dir.clone(), colors);

    // Render pass
    if !args.serve_only {
        info!("starting render pass...");
        let rendered = coordinator.render_all(&io, &world);
        info!("render complete: {rendered} tiles");
    }

    // Upload to remote host
    if let Some(ref dest) = args.upload {
        info!("generating static site...");
        dynmaprs::upload::generate_static_site(&args.cache_dir, &world.dimensions)?;

        info!("uploading to {dest}...");
        let cache_dir = args.cache_dir.clone();
        let dest = dest.clone();
        let workers = args.upload_workers;
        tokio::task::spawn_blocking(move || {
            dynmaprs::upload::upload(&cache_dir, &dest, Some(workers))
        })
        .await
        .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })??;
    }

    // Web server
    if !args.render_only {
        dynmaprs::web::start_server(
            args.world.clone(),
            args.cache_dir,
            world.dimensions,
            &args.bind,
        )
        .await?;
    }

    Ok(())
}
