use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use flate2::read::{GzDecoder, ZlibDecoder};

use super::{Clock, Decompress, FileMetadata, FileSystem, Io};

pub struct ProductionIo;

impl FileSystem for ProductionIo {
    fn read_file(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn read_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(path)? {
            entries.push(entry?.path());
        }
        Ok(entries)
    }

    fn metadata(&self, path: &Path) -> io::Result<FileMetadata> {
        let meta = std::fs::metadata(path)?;
        Ok(FileMetadata {
            modified: meta.modified()?,
            len: meta.len(),
            is_dir: meta.is_dir(),
        })
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
}

impl Clock for ProductionIo {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

impl Decompress for ProductionIo {
    fn zlib_decompress(&self, input: &[u8], output: &mut Vec<u8>) -> io::Result<()> {
        let mut decoder = ZlibDecoder::new(input);
        decoder.read_to_end(output)?;
        Ok(())
    }

    fn gzip_decompress(&self, input: &[u8], output: &mut Vec<u8>) -> io::Result<()> {
        let mut decoder = GzDecoder::new(input);
        decoder.read_to_end(output)?;
        Ok(())
    }
}

impl Io for ProductionIo {}
