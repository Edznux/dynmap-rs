use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::{self, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

use ssh2::{Session, Sftp};
use tracing::info;

use crate::web::render_index_html;
use crate::world::DimensionInfo;

const DEFAULT_WORKERS: usize = 10;

// ---------------------------------------------------------------------------
// Destination parsing
// ---------------------------------------------------------------------------

pub struct Destination {
    pub user: String,
    pub host: String,
    pub port: u16,
    pub remote_path: String,
}

/// Parse `user@host:/path`, `user@host:port:/path`, or `host:/path`.
pub fn parse_destination(s: &str) -> Result<Destination, String> {
    let (user, rest) = if let Some(at_pos) = s.find('@') {
        (s[..at_pos].to_string(), &s[at_pos + 1..])
    } else {
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .unwrap_or_else(|_| "root".to_string());
        (user, s)
    };

    // rest is one of:
    // host:/path
    // host:port:/path
    // [ipv6]:/path
    // [ipv6]:port:/path
    let (host, after_host_colon) = if let Some(bracketed) = rest.strip_prefix('[') {
        let end = bracketed
            .find(']')
            .ok_or_else(|| "invalid bracketed host".to_string())?;
        let host = &bracketed[..end];
        let tail = &bracketed[end + 1..];
        let tail = tail
            .strip_prefix(':')
            .ok_or_else(|| "destination must contain ':' before remote path".to_string())?;
        (host, tail)
    } else {
        let colon_pos = rest
            .find(':')
            .ok_or_else(|| "destination must contain ':' before remote path".to_string())?;
        (&rest[..colon_pos], &rest[colon_pos + 1..])
    };

    if host.is_empty() {
        return Err("host is empty".to_string());
    }
    if after_host_colon.is_empty() {
        return Err("remote path is empty".to_string());
    }

    let (port, remote_path) = if let Some(second_colon) = after_host_colon.find(':') {
        let port_str = &after_host_colon[..second_colon];
        let port: u16 = port_str
            .parse()
            .map_err(|_| format!("invalid port: {port_str}"))?;
        (port, after_host_colon[second_colon + 1..].to_string())
    } else {
        (22, after_host_colon.to_string())
    };

    if remote_path.is_empty() {
        return Err("remote path is empty".to_string());
    }

    Ok(Destination {
        user,
        host: host.to_string(),
        port,
        remote_path,
    })
}

// ---------------------------------------------------------------------------
// Static site generation
// ---------------------------------------------------------------------------

/// Write `index.html` and `worlds.json` into `tile_cache_dir` for static hosting.
pub fn generate_static_site(
    tile_cache_dir: &Path,
    dimensions: &[DimensionInfo],
) -> io::Result<()> {
    let worlds = serde_json::json!({ "dimensions": dimensions });
    let worlds_path = tile_cache_dir.join("worlds.json");
    std::fs::write(&worlds_path, serde_json::to_string_pretty(&worlds).unwrap())?;
    info!("wrote {}", worlds_path.display());

    let index_path = tile_cache_dir.join("index.html");
    std::fs::write(&index_path, render_index_html("worlds.json", None))?;
    info!("wrote {}", index_path.display());

    Ok(())
}

// ---------------------------------------------------------------------------
// Incremental manifest
// ---------------------------------------------------------------------------

const MANIFEST_FILE: &str = ".upload_manifest.json";
const SKIP_FILES: &[&str] = &["colors.json", MANIFEST_FILE];

type Manifest = HashMap<String, u64>;

fn load_manifest(tile_cache_dir: &Path) -> Manifest {
    let path = tile_cache_dir.join(MANIFEST_FILE);
    if let Ok(data) = std::fs::read_to_string(&path) {
        serde_json::from_str(&data).unwrap_or_default()
    } else {
        HashMap::new()
    }
}

fn save_manifest(tile_cache_dir: &Path, manifest: &Manifest) -> io::Result<()> {
    let path = tile_cache_dir.join(MANIFEST_FILE);
    let data = serde_json::to_string(manifest).map_err(io::Error::other)?;
    std::fs::write(&path, data)
}

fn file_mtime_secs(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .and_then(|t| {
            t.duration_since(SystemTime::UNIX_EPOCH)
                .map_err(io::Error::other)
        })
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// SSH connection helpers
// ---------------------------------------------------------------------------

fn connect_sftp(host: &str, port: u16, user: &str) -> io::Result<Sftp> {
    let tcp = TcpStream::connect((host, port))?;
    let mut sess = Session::new().map_err(io::Error::other)?;
    sess.set_tcp_stream(tcp);
    sess.handshake()
        .map_err(io::Error::other)?;

    authenticate(&sess, user)?;
    if !sess.authenticated() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "authentication failed",
        ));
    }

    sess.sftp()
        .map_err(io::Error::other)
}

const CONNECT_MAX_RETRIES: u32 = 3;

fn connect_sftp_with_retry(host: &str, port: u16, user: &str) -> io::Result<Sftp> {
    let mut last_err = None;
    for attempt in 0..CONNECT_MAX_RETRIES {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(500 * attempt as u64));
        }
        match connect_sftp(host, port, user) {
            Ok(sftp) => return Ok(sftp),
            Err(e) => {
                info!("connection attempt {} failed: {e}", attempt + 1);
                last_err = Some(e);
            }
        }
    }
    Err(last_err.unwrap())
}

fn authenticate(sess: &Session, user: &str) -> io::Result<()> {
    // Try SSH agent first
    if let Ok(mut agent) = sess.agent() {
        if agent.connect().is_ok() {
            let _ = agent.list_identities();
            if let Ok(identities) = agent.identities() {
                for identity in identities {
                    if agent.userauth(user, &identity).is_ok() {
                        return Ok(());
                    }
                }
            }
        }
    }

    // Fall back to key files
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let key_paths = [
        PathBuf::from(&home).join(".ssh/id_ed25519"),
        PathBuf::from(&home).join(".ssh/id_rsa"),
    ];

    for key_path in &key_paths {
        if key_path.exists()
            && sess
                .userauth_pubkey_file(user, None, key_path, None)
                .is_ok()
        {
            return Ok(());
        }
    }

    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        "SSH authentication failed: no agent or key worked",
    ))
}

// ---------------------------------------------------------------------------
// File collection
// ---------------------------------------------------------------------------

fn collect_files(dir: &Path) -> io::Result<Vec<(PathBuf, String)>> {
    let mut result = Vec::new();
    collect_files_inner(dir, dir, &mut result)?;
    Ok(result)
}

fn collect_files_inner(
    base: &Path,
    current: &Path,
    out: &mut Vec<(PathBuf, String)>,
) -> io::Result<()> {
    for entry in std::fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files_inner(base, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(io::Error::other)?;
            let rel_str = rel.to_string_lossy().to_string();

            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if SKIP_FILES.contains(&file_name) {
                continue;
            }

            out.push((path, rel_str));
        }
    }
    Ok(())
}

/// Ensure a remote directory and all parents exist.
fn ensure_remote_dir(sftp: &Sftp, path: &str) {
    let mut current = String::new();
    for part in path.split('/').filter(|s| !s.is_empty()) {
        if current.is_empty() && path.starts_with('/') {
            current = format!("/{part}");
        } else if current.is_empty() {
            current = part.to_string();
        } else {
            current = format!("{current}/{part}");
        }
        let _ = sftp.mkdir(Path::new(&current), 0o755);
    }
}

// ---------------------------------------------------------------------------
// SFTP upload (concurrent workers)
// ---------------------------------------------------------------------------

/// Upload tiles from `tile_cache_dir` to the remote SFTP destination.
///
/// Uses `workers` parallel SSH connections for throughput (default 10).
pub fn upload(tile_cache_dir: &Path, destination: &str, workers: Option<usize>) -> io::Result<()> {
    let workers = workers.unwrap_or(DEFAULT_WORKERS);
    let dest = parse_destination(destination)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

    info!(
        "connecting to {}@{}:{} -> {} ({} workers)",
        dest.user, dest.host, dest.port, dest.remote_path, workers
    );

    // Collect local files and compute work list
    let local_files = collect_files(tile_cache_dir)?;
    let old_manifest = load_manifest(tile_cache_dir);
    let mut new_manifest = Manifest::new();

    let mut to_upload: Vec<(PathBuf, String)> = Vec::new();
    for (abs_path, rel_path) in &local_files {
        let mtime = file_mtime_secs(abs_path);
        new_manifest.insert(rel_path.clone(), mtime);

        if let Some(&old_mtime) = old_manifest.get(rel_path) {
            if mtime <= old_mtime {
                continue;
            }
        }
        to_upload.push((abs_path.clone(), rel_path.clone()));
    }

    // Files to delete remotely
    let current_rel_paths: HashSet<&String> = local_files.iter().map(|(_, rel)| rel).collect();
    let to_delete: Vec<String> = old_manifest
        .keys()
        .filter(|k| !current_rel_paths.contains(k))
        .cloned()
        .collect();

    info!(
        "{} files total, {} to upload, {} to delete",
        local_files.len(),
        to_upload.len(),
        to_delete.len()
    );

    if to_upload.is_empty() && to_delete.is_empty() {
        save_manifest(tile_cache_dir, &new_manifest)?;
        info!("nothing to transfer");
        return Ok(());
    }

    // First connection — used for setup, then handed to worker 0
    let first_sftp = connect_sftp(&dest.host, dest.port, &dest.user)?;
    info!("authenticated to {}@{}", dest.user, dest.host);

    // Delete stale remote files
    if !to_delete.is_empty() {
        for rel in &to_delete {
            let remote = format!("{}/{}", dest.remote_path, rel);
            let _ = first_sftp.unlink(Path::new(&remote));
        }
        info!("deleted {} stale remote files", to_delete.len());
    }

    // Pre-create all needed remote directories (sorted so parents come first)
    let mut dirs_needed = BTreeSet::new();
    for (_, rel_path) in &to_upload {
        let remote = format!("{}/{}", dest.remote_path, rel_path);
        if let Some(parent) = Path::new(&remote).parent() {
            dirs_needed.insert(parent.to_string_lossy().to_string());
        }
    }
    for dir in &dirs_needed {
        ensure_remote_dir(&first_sftp, dir);
    }

    // Spawn worker threads with lock-free work claiming.
    // Worker 0 reuses the control connection; workers 1..N open new ones.
    let work = Arc::new(to_upload);
    let next_index = Arc::new(AtomicUsize::new(0));
    let total_bytes = Arc::new(AtomicU64::new(0));
    let uploaded_count = Arc::new(AtomicUsize::new(0));
    let total = work.len();
    let actual_workers = workers.min(total).max(1);

    info!("uploading {total} files with {actual_workers} workers...");

    let upload_worker = |sftp: Sftp,
                         work: Arc<Vec<(PathBuf, String)>>,
                         next_index: Arc<AtomicUsize>,
                         total_bytes: Arc<AtomicU64>,
                         uploaded_count: Arc<AtomicUsize>,
                         remote_base: String,
                         total: usize|
     -> io::Result<()> {
        loop {
            let i = next_index.fetch_add(1, Ordering::Relaxed);
            if i >= work.len() {
                break;
            }

            let (abs_path, rel_path) = &work[i];
            let remote_path = format!("{remote_base}/{rel_path}");

            let data = std::fs::read(abs_path)?;

            let mut remote_file = sftp.create(Path::new(&remote_path)).map_err(|e| {
                io::Error::other(format!("{remote_path}: {e}"))
            })?;
            remote_file.write_all(&data)?;

            total_bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
            let count = uploaded_count.fetch_add(1, Ordering::Relaxed) + 1;
            if count.is_multiple_of(200) || count == total {
                info!("uploaded {count}/{total} files...");
            }
        }
        Ok(())
    };

    // Spawn workers 1..N on new threads with new connections
    let mut handles = Vec::with_capacity(actual_workers - 1);
    for _ in 1..actual_workers {
        let work = Arc::clone(&work);
        let next_index = Arc::clone(&next_index);
        let total_bytes = Arc::clone(&total_bytes);
        let uploaded_count = Arc::clone(&uploaded_count);
        let host = dest.host.clone();
        let port = dest.port;
        let user = dest.user.clone();
        let remote_base = dest.remote_path.clone();

        handles.push(std::thread::spawn(move || -> io::Result<()> {
            let sftp = connect_sftp_with_retry(&host, port, &user)?;
            upload_worker(sftp, work, next_index, total_bytes, uploaded_count, remote_base, total)
        }));
    }

    // Worker 0 runs on current thread, reusing the first connection
    let worker0_result = upload_worker(
        first_sftp,
        Arc::clone(&work),
        Arc::clone(&next_index),
        Arc::clone(&total_bytes),
        Arc::clone(&uploaded_count),
        dest.remote_path.clone(),
        total,
    );

    // Join spawned workers
    let mut errors: Vec<io::Error> = Vec::new();
    if let Err(e) = worker0_result {
        errors.push(e);
    }
    for handle in handles {
        match handle
            .join()
            .map_err(|_| io::Error::other("worker thread panicked"))
        {
            Ok(Ok(())) => {}
            Ok(Err(e)) | Err(e) => errors.push(e),
        }
    }

    let count = uploaded_count.load(Ordering::Relaxed);
    if count < total {
        // Some files weren't uploaded — report the first error
        let msg = errors
            .into_iter()
            .next()
            .unwrap_or_else(|| io::Error::other("unknown upload failure"));
        return Err(msg);
    }

    if !errors.is_empty() {
        // All files uploaded but some workers had connection issues — just warn
        info!(
            "{} worker(s) had errors but all files were uploaded",
            errors.len()
        );
    }

    save_manifest(tile_cache_dir, &new_manifest)?;

    let mb = total_bytes.load(Ordering::Relaxed) as f64 / (1024.0 * 1024.0);
    info!("upload complete: {count} files, {mb:.1} MB transferred");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_destination;

    #[test]
    fn parse_destination_legacy_formats() {
        let d = parse_destination("alice@example.com:/var/www/map").expect("valid destination");
        assert_eq!(d.user, "alice");
        assert_eq!(d.host, "example.com");
        assert_eq!(d.port, 22);
        assert_eq!(d.remote_path, "/var/www/map");

        let d =
            parse_destination("example.com:2222:/var/www/map").expect("valid destination");
        assert_eq!(d.host, "example.com");
        assert_eq!(d.port, 2222);
        assert_eq!(d.remote_path, "/var/www/map");
    }

    #[test]
    fn parse_destination_bracketed_ipv6_formats() {
        let d = parse_destination("alice@[2001:db8::1]:/srv/map").expect("valid destination");
        assert_eq!(d.user, "alice");
        assert_eq!(d.host, "2001:db8::1");
        assert_eq!(d.port, 22);
        assert_eq!(d.remote_path, "/srv/map");

        let d =
            parse_destination("[2001:db8::1]:2200:/srv/map").expect("valid destination");
        assert_eq!(d.host, "2001:db8::1");
        assert_eq!(d.port, 2200);
        assert_eq!(d.remote_path, "/srv/map");
    }

    #[test]
    fn parse_destination_rejects_invalid_input() {
        assert!(parse_destination("alice@:/srv/map").is_err());
        assert!(parse_destination("[2001:db8::1:/srv/map").is_err());
        assert!(parse_destination("example.com:notaport:/srv/map").is_err());
        assert!(parse_destination("example.com:").is_err());
    }
}
