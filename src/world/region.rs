use std::io;
use std::path::Path;

use crate::io::Io;

/// Parsed region file header info for a single chunk.
#[derive(Debug, Clone, Copy)]
pub struct ChunkLocation {
    /// Sector offset (multiply by 4096 for byte offset).
    pub offset: u32,
    /// Number of 4096-byte sectors.
    pub sector_count: u8,
    /// Timestamp of last save.
    pub timestamp: u32,
}

/// A parsed .mca region file.
pub struct Region {
    pub region_x: i32,
    pub region_z: i32,
    data: Vec<u8>,
    locations: [ChunkLocation; 1024],
}

impl Region {
    fn checked_add(base: usize, add: usize, context: &str) -> io::Result<usize> {
        base.checked_add(add).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("overflow while computing {context}"),
            )
        })
    }

    fn checked_mul(base: usize, mul: usize, context: &str) -> io::Result<usize> {
        base.checked_mul(mul).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("overflow while computing {context}"),
            )
        })
    }

    fn chunk_compressed_view(
        &self,
        loc: &ChunkLocation,
    ) -> io::Result<(u8, &[u8])> {
        let byte_offset = Self::checked_mul(loc.offset as usize, 4096, "chunk byte offset")?;
        let min_header_end = Self::checked_add(byte_offset, 5, "chunk header end")?;
        if min_header_end > self.data.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "chunk offset out of bounds",
            ));
        }

        let chunk_len = u32::from_be_bytes([
            self.data[byte_offset],
            self.data[byte_offset + 1],
            self.data[byte_offset + 2],
            self.data[byte_offset + 3],
        ]) as usize;
        if chunk_len == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid chunk length 0",
            ));
        }

        let chunk_end = Self::checked_add(byte_offset, 4, "chunk end base")?;
        let chunk_end = Self::checked_add(chunk_end, chunk_len, "chunk end")?;
        if chunk_end > self.data.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "chunk length out of bounds",
            ));
        }

        let sector_span = Self::checked_mul(loc.sector_count as usize, 4096, "chunk sector span")?;
        let sector_end = Self::checked_add(byte_offset, sector_span, "chunk sector end")?;
        if chunk_end > sector_end {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "chunk length exceeds allocated sectors",
            ));
        }

        let compression_type = self.data[byte_offset + 4];
        let compressed = &self.data[byte_offset + 5..chunk_end];
        Ok((compression_type, compressed))
    }

    /// Parse a region file from bytes.
    pub fn from_bytes(region_x: i32, region_z: i32, data: Vec<u8>) -> io::Result<Self> {
        if data.len() < 8192 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "region file too small for header",
            ));
        }

        let mut locations = [ChunkLocation {
            offset: 0,
            sector_count: 0,
            timestamp: 0,
        }; 1024];

        for (i, loc) in locations.iter_mut().enumerate() {
            let off = i * 4;
            let offset =
                ((data[off] as u32) << 16) | ((data[off + 1] as u32) << 8) | (data[off + 2] as u32);
            let sector_count = data[off + 3];

            let ts_off = 4096 + i * 4;
            let timestamp = u32::from_be_bytes([
                data[ts_off],
                data[ts_off + 1],
                data[ts_off + 2],
                data[ts_off + 3],
            ]);

            *loc = ChunkLocation {
                offset,
                sector_count,
                timestamp,
            };
        }

        Ok(Region {
            region_x,
            region_z,
            data,
            locations,
        })
    }

    /// Load a region from an .mca file path.
    pub fn load<I: Io>(io: &I, path: &Path) -> io::Result<Self> {
        // Parse region coords from filename: r.X.Z.mca
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid region filename"))?;
        let parts: Vec<&str> = stem.split('.').collect();
        if parts.len() < 3 || parts[0] != "r" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unexpected region filename format: {stem}"),
            ));
        }
        let region_x: i32 = parts[1].parse().map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("bad region X: {e}"),
            )
        })?;
        let region_z: i32 = parts[2].parse().map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("bad region Z: {e}"),
            )
        })?;

        let data = io.read_file(path)?;
        Self::from_bytes(region_x, region_z, data)
    }

    /// Check if a chunk slot is populated.
    pub fn chunk_exists(&self, local_x: usize, local_z: usize) -> bool {
        debug_assert!(local_x < 32 && local_z < 32);
        let loc = &self.locations[local_z * 32 + local_x];
        loc.offset != 0 && loc.sector_count != 0
    }

    /// Extract raw (compressed) chunk data for a given local chunk position.
    /// Returns the decompressed chunk NBT bytes.
    pub fn get_chunk_data<I: Io>(
        &self,
        io: &I,
        local_x: usize,
        local_z: usize,
    ) -> io::Result<Option<Vec<u8>>> {
        debug_assert!(local_x < 32 && local_z < 32);
        let loc = &self.locations[local_z * 32 + local_x];
        if loc.offset == 0 || loc.sector_count == 0 {
            return Ok(None);
        }

        let (compression_type, compressed) = self.chunk_compressed_view(loc)?;

        let mut decompressed = Vec::with_capacity(compressed.len() * 4);
        match compression_type {
            1 => io.gzip_decompress(compressed, &mut decompressed)?,
            2 => io.zlib_decompress(compressed, &mut decompressed)?,
            3 => {
                // Uncompressed
                decompressed.extend_from_slice(compressed);
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unknown compression type {compression_type}"),
                ));
            }
        }

        Ok(Some(decompressed))
    }

    /// Extract and decompress chunk data into a provided buffer (avoids allocation).
    /// Returns true if chunk was decompressed, false if chunk doesn't exist.
    pub fn decompress_chunk_into<I: Io>(
        &self,
        io: &I,
        local_x: usize,
        local_z: usize,
        buf: &mut Vec<u8>,
    ) -> io::Result<bool> {
        debug_assert!(local_x < 32 && local_z < 32);
        let loc = &self.locations[local_z * 32 + local_x];
        if loc.offset == 0 || loc.sector_count == 0 {
            return Ok(false);
        }

        let (compression_type, compressed) = self.chunk_compressed_view(loc)?;

        buf.clear();
        match compression_type {
            1 => io.gzip_decompress(compressed, buf)?,
            2 => io.zlib_decompress(compressed, buf)?,
            3 => buf.extend_from_slice(compressed),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unknown compression type {compression_type}"),
                ));
            }
        }

        Ok(true)
    }

    /// Get the timestamp for a chunk.
    pub fn chunk_timestamp(&self, local_x: usize, local_z: usize) -> u32 {
        debug_assert!(local_x < 32 && local_z < 32);
        self.locations[local_z * 32 + local_x].timestamp
    }
}

#[cfg(test)]
mod tests {
    use super::Region;
    use crate::io::production::ProductionIo;

    #[test]
    fn chunk_len_zero_returns_error_instead_of_panicking() {
        let mut data = vec![0u8; 8197];
        // First chunk location: offset=2 sectors (byte 8192), sector_count=1.
        data[0] = 0;
        data[1] = 0;
        data[2] = 2;
        data[3] = 1;
        // chunk_len=0 (bytes 8192..8195), compression byte exists at 8196.
        data[8196] = 3;

        let region = Region::from_bytes(0, 0, data).expect("valid region header");
        let io = ProductionIo;

        let get_res = region.get_chunk_data(&io, 0, 0);
        assert!(get_res.is_err());

        let mut out = Vec::new();
        let dec_res = region.decompress_chunk_into(&io, 0, 0, &mut out);
        assert!(dec_res.is_err());
    }
}
