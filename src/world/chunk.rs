use std::io;

use crate::nbt::{self, SectionNbt};

use super::block::BlockState;

/// Number of possible section slots: Y=-4..19 → 24 entries.
const SECTION_COUNT: usize = 24;
/// Offset to convert section Y to array index: index = y + 4.
const SECTION_Y_OFFSET: i8 = 4;

/// A parsed chunk section (16x16x16 blocks).
pub struct ChunkSection<'a> {
    pub y: i8,
    pub palette: Vec<BlockState<'a>>,
    /// Raw big-endian bytes of the packed block state indices (TAG_LONG_ARRAY data).
    /// Empty slice if single-block palette.
    pub block_data_raw: &'a [u8],
    pub bits_per_entry: u32,
}

impl<'a> ChunkSection<'a> {
    /// Get the block at local position (x, y, z) within this section (0..15 each).
    pub fn get_block(&self, x: usize, y: usize, z: usize) -> &BlockState<'a> {
        debug_assert!(x < 16 && y < 16 && z < 16);
        if self.palette.len() == 1 {
            return &self.palette[0];
        }
        if self.block_data_raw.is_empty() {
            return &self.palette[0];
        }

        let index = y * 256 + z * 16 + x;
        let entries_per_long = 64 / self.bits_per_entry as usize;
        let long_index = index / entries_per_long;
        let bit_offset = (index % entries_per_long) * self.bits_per_entry as usize;
        let mask = (1u64 << self.bits_per_entry) - 1;

        let byte_offset = long_index * 8;
        if byte_offset + 8 > self.block_data_raw.len() {
            return &self.palette[0];
        }

        let packed = u64::from_be_bytes([
            self.block_data_raw[byte_offset],
            self.block_data_raw[byte_offset + 1],
            self.block_data_raw[byte_offset + 2],
            self.block_data_raw[byte_offset + 3],
            self.block_data_raw[byte_offset + 4],
            self.block_data_raw[byte_offset + 5],
            self.block_data_raw[byte_offset + 6],
            self.block_data_raw[byte_offset + 7],
        ]);
        let palette_index = ((packed >> bit_offset) & mask) as usize;

        if palette_index < self.palette.len() {
            &self.palette[palette_index]
        } else {
            &self.palette[0]
        }
    }
}

/// A parsed chunk with sections stored in a fixed-size array for O(1) lookup.
pub struct Chunk<'a> {
    pub x: i32,
    pub z: i32,
    /// Sections indexed by (section_y + SECTION_Y_OFFSET). Y ranges -4..19.
    sections: [Option<ChunkSection<'a>>; SECTION_COUNT],
    /// Min section Y present (for scanning bounds).
    min_section_y: i8,
    /// WORLD_SURFACE heightmap: 256 entries (16x16), values are absolute Y.
    pub heightmap: Option<Vec<i32>>,
}

impl<'a> Chunk<'a> {
    /// Parse chunk from decompressed NBT data using the selective parser.
    pub fn parse(data: &'a [u8]) -> io::Result<Self> {
        let chunk_nbt = nbt::NbtReader::new(data).parse_chunk_selective()?;

        let mut sections: [Option<ChunkSection<'a>>; SECTION_COUNT] =
            std::array::from_fn(|_| None);
        let mut min_section_y: i8 = 0;
        let mut has_any = false;

        for section_nbt in chunk_nbt.sections {
            if let Some(section) = Self::parse_section(section_nbt)? {
                let idx = (section.y as i16 + SECTION_Y_OFFSET as i16) as usize;
                if idx < SECTION_COUNT {
                    if !has_any || section.y < min_section_y {
                        min_section_y = section.y;
                    }
                    has_any = true;
                    sections[idx] = Some(section);
                }
            }
        }

        let heightmap = Self::parse_heightmap_raw(chunk_nbt.heightmap_raw);

        Ok(Chunk {
            x: chunk_nbt.x_pos,
            z: chunk_nbt.z_pos,
            sections,
            min_section_y: if has_any { min_section_y } else { -4 },
            heightmap,
        })
    }

    fn parse_section(section_nbt: SectionNbt<'a>) -> io::Result<Option<ChunkSection<'a>>> {
        if section_nbt.palette.is_empty() {
            return Ok(None);
        }

        let mut palette = Vec::with_capacity(section_nbt.palette.len());
        for entry in section_nbt.palette {
            let mut block = BlockState::new(entry.name);
            block.properties = entry.properties;
            palette.push(block);
        }

        let bits_per_entry = if palette.len() <= 1 {
            4
        } else {
            let bits = (palette.len() as f64).log2().ceil() as u32;
            bits.max(4)
        };

        Ok(Some(ChunkSection {
            y: section_nbt.y,
            palette,
            block_data_raw: section_nbt.block_data_raw,
            bits_per_entry,
        }))
    }

    fn parse_heightmap_raw(raw: &[u8]) -> Option<Vec<i32>> {
        if raw.is_empty() {
            return None;
        }

        // Heightmap is packed 9 bits per entry, 7 entries per long, 256 total entries
        let bits_per_entry = 9;
        let entries_per_long = 64 / bits_per_entry;
        let mask = (1u64 << bits_per_entry) - 1;
        let num_longs = raw.len() / 8;
        let mut heights = Vec::with_capacity(256);

        for z in 0..16 {
            for x in 0..16 {
                let index = z * 16 + x;
                let long_index = index / entries_per_long;
                let bit_offset = (index % entries_per_long) * bits_per_entry;

                if long_index < num_longs {
                    let byte_off = long_index * 8;
                    let packed_val = u64::from_be_bytes([
                        raw[byte_off],
                        raw[byte_off + 1],
                        raw[byte_off + 2],
                        raw[byte_off + 3],
                        raw[byte_off + 4],
                        raw[byte_off + 5],
                        raw[byte_off + 6],
                        raw[byte_off + 7],
                    ]);
                    let val = ((packed_val >> bit_offset) & mask) as i32;
                    // Heightmap values are relative to world minimum (-64 in 1.18+)
                    heights.push(val - 64);
                } else {
                    heights.push(0);
                }
            }
        }

        Some(heights)
    }

    /// Get the block at world-relative position within this chunk.
    /// x, z are 0..15 local coords, y is absolute world Y.
    #[inline]
    pub fn get_block(&self, x: usize, y: i32, z: usize) -> Option<&BlockState<'a>> {
        let section_y = (y >> 4) as i8;
        let local_y = ((y & 0xF) + 16) as usize % 16;

        let idx = (section_y as i16 + SECTION_Y_OFFSET as i16) as usize;
        if idx >= SECTION_COUNT {
            return None;
        }
        let section = self.sections[idx].as_ref()?;
        Some(section.get_block(x, local_y, z))
    }

    /// Get the top non-air block at (x, z). Uses heightmap if available, else scans.
    pub fn get_top_block(&self, x: usize, z: usize) -> Option<(i32, &BlockState<'a>)> {
        let start_y = if let Some(ref hm) = self.heightmap {
            let idx = z * 16 + x;
            if idx < hm.len() {
                hm[idx]
            } else {
                320
            }
        } else {
            320
        };

        // Walk downward from heightmap value
        for y in (i32::from(self.min_section_y) * 16..=start_y).rev() {
            if let Some(block) = self.get_block(x, y, z) {
                if !block.is_air() {
                    return Some((y, block));
                }
            }
        }
        None
    }
}
