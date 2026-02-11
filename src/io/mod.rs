pub mod production;
pub mod simulation;

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct FileMetadata {
    pub modified: SystemTime,
    pub len: u64,
    pub is_dir: bool,
}

pub trait FileSystem {
    fn read_file(&self, path: &Path) -> io::Result<Vec<u8>>;
    fn read_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>>;
    fn metadata(&self, path: &Path) -> io::Result<FileMetadata>;
    fn exists(&self, path: &Path) -> bool;
}

pub trait Clock {
    fn now(&self) -> SystemTime;
}

pub trait Decompress {
    fn zlib_decompress(&self, input: &[u8], output: &mut Vec<u8>) -> io::Result<()>;
    fn gzip_decompress(&self, input: &[u8], output: &mut Vec<u8>) -> io::Result<()>;
}

pub trait Io: FileSystem + Clock + Decompress + Send + Sync {}
