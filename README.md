# dynmaprs

A fast, single-binary Minecraft map renderer and web server written in Rust. Renders top-down tile maps from world saves and serves them via a Leaflet-based web UI. No plugins, no Java runtime, no external dependencies.

**[Live demo](https://edznux.fr/dynmap/)** (modded 1.21.1 world, 8 dimensions)

## Features

- Parallel region-file rendering with Rayon
- Incremental re-renders — only touches regions whose `.mca` files changed
- Vanilla block colors (~300) + automatic texture extraction from mod `.jar` files
- All vanilla and modded dimensions auto-discovered
- Built-in web server with live player positions
- Built-in SFTP upload for static hosting (no rsync/scp needed)

## Usage

```
dynmaprs --world /path/to/world
```

This renders all dimensions and starts a web server on `http://0.0.0.0:8080`.

### Options

```
-w, --world <PATH>            Path to the Minecraft world directory
-c, --cache-dir <PATH>        Tile cache directory [default: tile_cache]
-b, --bind <ADDR>             Web server bind address [default: 0.0.0.0:8080]
    --assets-dir <PATH>...    Directories containing .jar files for texture extraction
    --render-only             Render tiles and exit (no web server)
    --serve-only              Serve existing tiles without re-rendering
    --upload <DEST>           SFTP upload destination (e.g. user@host:/var/www/map)
    --upload-workers <N>      Concurrent SFTP connections [default: 10]
```

### Examples

Render a modded world with texture extraction:

```sh
dynmaprs -w /srv/minecraft/world --assets-dir /srv/minecraft/mods
```

Render and deploy to a static host:

```sh
dynmaprs -w /srv/minecraft/world --render-only --upload deploy@myserver:/var/www/map
```

Only re-render, skip unchanged regions:

```sh
dynmaprs -w /srv/minecraft/world --render-only
```

## Building

```sh
cargo build --release
```

The binary statically links OpenSSL (via `vendored-openssl`) so it has no runtime dependencies.

## Fuzzing

Install `cargo-fuzz` once:

```sh
cargo install cargo-fuzz
```

Run a quick smoke pass (30s each target):

```sh
cargo fuzz run fuzz_nbt_root -- -max_total_time=30
cargo fuzz run fuzz_nbt_chunk_selective -- -max_total_time=30
cargo fuzz run fuzz_region_chunk_pipeline -- -max_total_time=30
```

Run a longer campaign:

```sh
cargo fuzz run fuzz_region_chunk_pipeline -- -max_total_time=600
```

Useful outputs:

- Crashes/reproducers are written to `fuzz/artifacts/<target>/`.
- Seed corpus lives in `fuzz/corpus/<target>/`.
