use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{Clock, Decompress, FileMetadata, FileSystem, Io};

pub struct SimulationIo {
    files: HashMap<PathBuf, Vec<u8>>,
    time: SystemTime,
}

impl SimulationIo {
    pub fn new() -> Self {
        Self {
            files: HashMap::new(),
            time: SystemTime::UNIX_EPOCH,
        }
    }

    pub fn add_file(&mut self, path: PathBuf, data: Vec<u8>) {
        self.files.insert(path, data);
    }

    pub fn set_time(&mut self, time: SystemTime) {
        self.time = time;
    }
}

impl FileSystem for SimulationIo {
    fn read_file(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("{path:?} not found")))
    }

    fn read_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        let mut entries = Vec::new();
        for key in self.files.keys() {
            if let Ok(rest) = key.strip_prefix(path) {
                // Only immediate children (one component)
                if rest.components().count() == 1 {
                    entries.push(key.clone());
                }
            }
        }
        entries.sort();
        Ok(entries)
    }

    fn metadata(&self, path: &Path) -> io::Result<FileMetadata> {
        if let Some(data) = self.files.get(path) {
            Ok(FileMetadata {
                modified: self.time,
                len: data.len() as u64,
                is_dir: false,
            })
        } else {
            // Check if it's a "directory" (prefix of any file)
            let is_dir = self.files.keys().any(|k| k.starts_with(path) && k != path);
            if is_dir {
                Ok(FileMetadata {
                    modified: self.time,
                    len: 0,
                    is_dir: true,
                })
            } else {
                Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("{path:?} not found"),
                ))
            }
        }
    }

    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(path)
            || self.files.keys().any(|k| k.starts_with(path) && k != path)
    }
}

impl Clock for SimulationIo {
    fn now(&self) -> SystemTime {
        self.time
    }
}

impl Decompress for SimulationIo {
    fn zlib_decompress(&self, input: &[u8], output: &mut Vec<u8>) -> io::Result<()> {
        // In simulation, use real decompression (test data may be real compressed data)
        use flate2::read::ZlibDecoder;
        use std::io::Read;
        let mut decoder = ZlibDecoder::new(input);
        decoder.read_to_end(output)?;
        Ok(())
    }

    fn gzip_decompress(&self, input: &[u8], output: &mut Vec<u8>) -> io::Result<()> {
        use flate2::read::GzDecoder;
        use std::io::Read;
        let mut decoder = GzDecoder::new(input);
        decoder.read_to_end(output)?;
        Ok(())
    }
}

impl Io for SimulationIo {}
