pub mod types;

use std::io;

use self::types::*;

/// Hard upper bound for list/array element counts while parsing untrusted data.
/// Large enough for practical data, but prevents attacker-controlled OOM allocations.
const MAX_COLLECTION_ITEMS: usize = 1_000_000;

/// A palette entry from a chunk section's block_states, borrowing from NBT data.
#[derive(Debug)]
pub struct PaletteEntry<'a> {
    pub name: &'a str,
    pub properties: Vec<(&'a str, &'a str)>,
}

/// A parsed section from selective chunk parsing.
#[derive(Debug)]
pub struct SectionNbt<'a> {
    pub y: i8,
    pub palette: Vec<PaletteEntry<'a>>,
    /// Raw bytes of the TAG_LONG_ARRAY data (big-endian i64s), or empty if single-palette.
    pub block_data_raw: &'a [u8],
}

/// Result of selectively parsing only the fields we need from a chunk NBT.
#[derive(Debug)]
pub struct ChunkNbt<'a> {
    pub x_pos: i32,
    pub z_pos: i32,
    pub sections: Vec<SectionNbt<'a>>,
    /// Raw bytes of the WORLD_SURFACE heightmap TAG_LONG_ARRAY (big-endian i64s).
    pub heightmap_raw: &'a [u8],
}

/// Zero-copy NBT parser operating on a byte slice.
pub struct NbtReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> NbtReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Parse the root compound tag (reads the tag type byte, name, and compound body).
    pub fn parse_root(&mut self) -> io::Result<(&'a str, Tag<'a>)> {
        let tag_type = self.read_u8()?;
        if tag_type != TAG_COMPOUND {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("expected root compound tag (10), got {tag_type}"),
            ));
        }
        let name = self.read_string()?;
        let value = self.read_compound()?;
        Ok((name, value))
    }

    fn read_u8(&mut self) -> io::Result<u8> {
        if self.pos >= self.data.len() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "unexpected end of NBT data",
            ));
        }
        let v = self.data[self.pos];
        self.pos += 1;
        Ok(v)
    }

    fn read_i8(&mut self) -> io::Result<i8> {
        Ok(self.read_u8()? as i8)
    }

    fn read_i16(&mut self) -> io::Result<i16> {
        self.ensure(2)?;
        let v = i16::from_be_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }

    fn read_u16(&mut self) -> io::Result<u16> {
        self.ensure(2)?;
        let v = u16::from_be_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }

    fn read_i32(&mut self) -> io::Result<i32> {
        self.ensure(4)?;
        let v = i32::from_be_bytes([
            self.data[self.pos],
            self.data[self.pos + 1],
            self.data[self.pos + 2],
            self.data[self.pos + 3],
        ]);
        self.pos += 4;
        Ok(v)
    }

    fn read_i64(&mut self) -> io::Result<i64> {
        self.ensure(8)?;
        let v = i64::from_be_bytes([
            self.data[self.pos],
            self.data[self.pos + 1],
            self.data[self.pos + 2],
            self.data[self.pos + 3],
            self.data[self.pos + 4],
            self.data[self.pos + 5],
            self.data[self.pos + 6],
            self.data[self.pos + 7],
        ]);
        self.pos += 8;
        Ok(v)
    }

    fn read_f32(&mut self) -> io::Result<f32> {
        let bits = self.read_i32()? as u32;
        Ok(f32::from_bits(bits))
    }

    fn read_f64(&mut self) -> io::Result<f64> {
        let bits = self.read_i64()? as u64;
        Ok(f64::from_bits(bits))
    }

    fn read_string(&mut self) -> io::Result<&'a str> {
        let len = self.read_u16()? as usize;
        self.ensure(len)?;
        let start = self.pos;
        let end = start + len;
        let s = std::str::from_utf8(&self.data[start..end]).map_err(|e| {
            io::Error::new(io::ErrorKind::InvalidData, format!("invalid UTF-8: {e}"))
        })?;
        self.advance(len)?;
        Ok(s)
    }

    fn read_tag(&mut self, tag_type: u8) -> io::Result<Tag<'a>> {
        match tag_type {
            TAG_BYTE => Ok(Tag::Byte(self.read_i8()?)),
            TAG_SHORT => Ok(Tag::Short(self.read_i16()?)),
            TAG_INT => Ok(Tag::Int(self.read_i32()?)),
            TAG_LONG => Ok(Tag::Long(self.read_i64()?)),
            TAG_FLOAT => Ok(Tag::Float(self.read_f32()?)),
            TAG_DOUBLE => Ok(Tag::Double(self.read_f64()?)),
            TAG_BYTE_ARRAY => {
                let len = self.read_len_i32("TAG_BYTE_ARRAY length")?;
                self.ensure(len)?;
                let arr = &self.data[self.pos..self.pos + len];
                self.advance(len)?;
                Ok(Tag::ByteArray(arr))
            }
            TAG_STRING => Ok(Tag::String(self.read_string()?)),
            TAG_LIST => self.read_list(),
            TAG_COMPOUND => self.read_compound(),
            TAG_INT_ARRAY => {
                let len = self.read_len_i32("TAG_INT_ARRAY length")?;
                self.validate_collection_len(len, "TAG_INT_ARRAY length")?;
                let byte_len = self.checked_mul_len(len, 4, "TAG_INT_ARRAY byte length")?;
                self.ensure(byte_len)?;
                let mut arr = Vec::with_capacity(len);
                for _ in 0..len {
                    arr.push(self.read_i32()?);
                }
                Ok(Tag::IntArray(arr))
            }
            TAG_LONG_ARRAY => {
                let len = self.read_len_i32("TAG_LONG_ARRAY length")?;
                self.validate_collection_len(len, "TAG_LONG_ARRAY length")?;
                let byte_len = self.checked_mul_len(len, 8, "TAG_LONG_ARRAY byte length")?;
                self.ensure(byte_len)?;
                let mut arr = Vec::with_capacity(len);
                for _ in 0..len {
                    arr.push(self.read_i64()?);
                }
                Ok(Tag::LongArray(arr))
            }
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unknown tag type {tag_type}"),
            )),
        }
    }

    fn read_list(&mut self) -> io::Result<Tag<'a>> {
        let elem_type = self.read_u8()?;
        let len = self.read_i32()?;
        if len <= 0 {
            return Ok(Tag::List(Vec::new()));
        }
        let len = len as usize;
        self.validate_collection_len(len, "TAG_LIST length")?;
        let mut items = Vec::with_capacity(len);
        for _ in 0..len {
            items.push(self.read_tag(elem_type)?);
        }
        Ok(Tag::List(items))
    }

    fn read_compound(&mut self) -> io::Result<Tag<'a>> {
        let mut entries = Vec::new();
        loop {
            let tag_type = self.read_u8()?;
            if tag_type == TAG_END {
                break;
            }
            let name = self.read_string()?;
            let value = self.read_tag(tag_type)?;
            entries.push((name, value));
        }
        Ok(Tag::Compound(entries))
    }

    /// Skip a tag value without materializing it.
    pub fn skip_tag(&mut self, tag_type: u8) -> io::Result<()> {
        match tag_type {
            TAG_BYTE => self.advance(1)?,
            TAG_SHORT => self.advance(2)?,
            TAG_INT | TAG_FLOAT => self.advance(4)?,
            TAG_LONG | TAG_DOUBLE => self.advance(8)?,
            TAG_BYTE_ARRAY => {
                let len = self.read_len_i32("TAG_BYTE_ARRAY length")?;
                self.advance(len)?;
            }
            TAG_STRING => {
                let len = self.read_u16()? as usize;
                self.advance(len)?;
            }
            TAG_LIST => {
                let elem_type = self.read_u8()?;
                let len = self.read_i32()?;
                if len > 0 {
                    for _ in 0..len {
                        self.skip_tag(elem_type)?;
                    }
                }
            }
            TAG_COMPOUND => {
                loop {
                    let t = self.read_u8()?;
                    if t == TAG_END {
                        break;
                    }
                    // skip name
                    let name_len = self.read_u16()? as usize;
                    self.advance(name_len)?;
                    self.skip_tag(t)?;
                }
            }
            TAG_INT_ARRAY => {
                let len = self.read_len_i32("TAG_INT_ARRAY length")?;
                let byte_len = self.checked_mul_len(len, 4, "TAG_INT_ARRAY byte length")?;
                self.advance(byte_len)?;
            }
            TAG_LONG_ARRAY => {
                let len = self.read_len_i32("TAG_LONG_ARRAY length")?;
                let byte_len = self.checked_mul_len(len, 8, "TAG_LONG_ARRAY byte length")?;
                self.advance(byte_len)?;
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unknown tag type {tag_type}"),
                ));
            }
        }
        Ok(())
    }

    /// Parse a chunk NBT selectively: only reads xPos, zPos, sections (Y, block_states),
    /// and Heightmaps.WORLD_SURFACE. Skips everything else.
    pub fn parse_chunk_selective(&mut self) -> io::Result<ChunkNbt<'a>> {
        // Read root compound header
        let tag_type = self.read_u8()?;
        if tag_type != TAG_COMPOUND {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("expected root compound tag (10), got {tag_type}"),
            ));
        }
        // Skip root name
        let name_len = self.read_u16()? as usize;
        self.advance(name_len)?;

        let mut x_pos = 0i32;
        let mut z_pos = 0i32;
        let mut sections = Vec::new();
        let mut heightmap_raw: &'a [u8] = &[];

        // Walk root compound fields
        loop {
            let t = self.read_u8()?;
            if t == TAG_END {
                break;
            }
            let name = self.read_string()?;
            match name {
                "xPos" if t == TAG_INT => x_pos = self.read_i32()?,
                "zPos" if t == TAG_INT => z_pos = self.read_i32()?,
                "sections" => {
                    if t == TAG_LIST {
                        sections = self.read_sections_selective()?;
                    } else {
                        self.skip_tag(t)?;
                    }
                }
                "Heightmaps" => {
                    if t == TAG_COMPOUND {
                        heightmap_raw = self.read_heightmaps_selective()?;
                    } else {
                        self.skip_tag(t)?;
                    }
                }
                _ => self.skip_tag(t)?,
            }
        }

        Ok(ChunkNbt {
            x_pos,
            z_pos,
            sections,
            heightmap_raw,
        })
    }

    /// Read the sections list selectively.
    fn read_sections_selective(&mut self) -> io::Result<Vec<SectionNbt<'a>>> {
        let elem_type = self.read_u8()?;
        let len = self.read_i32()?;
        if len <= 0 || elem_type != TAG_COMPOUND {
            if len > 0 {
                for _ in 0..len {
                    self.skip_tag(elem_type)?;
                }
            }
            return Ok(Vec::new());
        }
        let len = len as usize;
        self.validate_collection_len(len, "sections length")?;
        let mut sections = Vec::with_capacity(len);
        for _ in 0..len {
            sections.push(self.read_one_section_selective()?);
        }
        // Filter out None sections (those without block_states)
        Ok(sections.into_iter().flatten().collect())
    }

    /// Read a single section compound selectively.
    fn read_one_section_selective(&mut self) -> io::Result<Option<SectionNbt<'a>>> {
        let mut y: i8 = 0;
        let mut palette: Option<Vec<PaletteEntry<'a>>> = None;
        let mut block_data_raw: &'a [u8] = &[];

        loop {
            let t = self.read_u8()?;
            if t == TAG_END {
                break;
            }
            let name = self.read_string()?;
            match name {
                "Y" if t == TAG_BYTE => y = self.read_i8()?,
                "block_states" => {
                    if t == TAG_COMPOUND {
                        // Parse block_states compound selectively
                        loop {
                            let bt = self.read_u8()?;
                            if bt == TAG_END {
                                break;
                            }
                            let bname = self.read_string()?;
                            match bname {
                                "palette" if bt == TAG_LIST => {
                                    palette = Some(self.read_palette_selective()?);
                                }
                                "data" if bt == TAG_LONG_ARRAY => {
                                    block_data_raw = self.read_long_array_raw()?;
                                }
                                _ => self.skip_tag(bt)?,
                            }
                        }
                    } else {
                        self.skip_tag(t)?;
                    }
                }
                _ => self.skip_tag(t)?,
            }
        }

        match palette {
            Some(p) if !p.is_empty() => Ok(Some(SectionNbt {
                y,
                palette: p,
                block_data_raw,
            })),
            _ => Ok(None),
        }
    }

    /// Read a palette list selectively: for each entry, read Name and Properties.
    fn read_palette_selective(&mut self) -> io::Result<Vec<PaletteEntry<'a>>> {
        let elem_type = self.read_u8()?;
        let len = self.read_i32()?;
        if len <= 0 || elem_type != TAG_COMPOUND {
            if len > 0 {
                for _ in 0..len {
                    self.skip_tag(elem_type)?;
                }
            }
            return Ok(Vec::new());
        }
        let len = len as usize;
        self.validate_collection_len(len, "palette length")?;
        let mut entries = Vec::with_capacity(len);
        for _ in 0..len {
            let mut name: &str = "minecraft:air";
            let mut properties = Vec::new();
            loop {
                let t = self.read_u8()?;
                if t == TAG_END {
                    break;
                }
                let field = self.read_string()?;
                match field {
                    "Name" if t == TAG_STRING => name = self.read_string()?,
                    "Properties" => {
                        if t == TAG_COMPOUND {
                            // Read compound of string→string
                            loop {
                                let pt = self.read_u8()?;
                                if pt == TAG_END {
                                    break;
                                }
                                let pkey = self.read_string()?;
                                if pt == TAG_STRING {
                                    let pval = self.read_string()?;
                                    properties.push((pkey, pval));
                                } else {
                                    self.skip_tag(pt)?;
                                }
                            }
                        } else {
                            self.skip_tag(t)?;
                        }
                    }
                    _ => self.skip_tag(t)?,
                }
            }
            entries.push(PaletteEntry { name, properties });
        }
        Ok(entries)
    }

    /// Read a TAG_LONG_ARRAY but return the raw bytes instead of parsing individual i64s.
    fn read_long_array_raw(&mut self) -> io::Result<&'a [u8]> {
        let len = self.read_len_i32("TAG_LONG_ARRAY length")?;
        let byte_len = self.checked_mul_len(len, 8, "TAG_LONG_ARRAY byte length")?;
        self.ensure(byte_len)?;
        let slice = &self.data[self.pos..self.pos + byte_len];
        self.advance(byte_len)?;
        Ok(slice)
    }

    /// Read Heightmaps compound, extract only WORLD_SURFACE as raw long array bytes.
    fn read_heightmaps_selective(&mut self) -> io::Result<&'a [u8]> {
        let mut result: &'a [u8] = &[];
        loop {
            let t = self.read_u8()?;
            if t == TAG_END {
                break;
            }
            let name = self.read_string()?;
            if name == "WORLD_SURFACE" && t == TAG_LONG_ARRAY {
                result = self.read_long_array_raw()?;
            } else {
                self.skip_tag(t)?;
            }
        }
        Ok(result)
    }

    fn ensure(&self, n: usize) -> io::Result<()> {
        let end = self.pos.checked_add(n).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("position overflow while advancing by {n} from {}", self.pos),
            )
        })?;
        if end > self.data.len() {
            Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                format!(
                    "need {n} bytes at position {}, but only {} remain",
                    self.pos,
                    self.data.len() - self.pos
                ),
            ))
        } else {
            Ok(())
        }
    }

    fn advance(&mut self, n: usize) -> io::Result<()> {
        self.ensure(n)?;
        self.pos += n;
        Ok(())
    }

    fn read_len_i32(&mut self, context: &str) -> io::Result<usize> {
        let len = self.read_i32()?;
        if len < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{context} is negative: {len}"),
            ));
        }
        Ok(len as usize)
    }

    fn checked_mul_len(&self, len: usize, elem_size: usize, context: &str) -> io::Result<usize> {
        len.checked_mul(elem_size).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{context} overflow for len={len}, elem_size={elem_size}"),
            )
        })
    }

    fn validate_collection_len(&self, len: usize, context: &str) -> io::Result<()> {
        if len > MAX_COLLECTION_ITEMS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{context} too large: {len} (max {})",
                    MAX_COLLECTION_ITEMS
                ),
            ));
        }
        Ok(())
    }
}

/// Convenience: parse a root compound from a byte slice.
pub fn parse_nbt(data: &[u8]) -> io::Result<(&str, Tag<'_>)> {
    NbtReader::new(data).parse_root()
}

#[cfg(test)]
mod tests {
    use super::{NbtReader, TAG_COMPOUND, TAG_END, TAG_STRING};

    #[test]
    fn parse_root_rejects_negative_int_array_length_without_panicking() {
        // Reproducer from fuzz_nbt_root:
        // root compound, unnamed INT_ARRAY with negative length.
        let data = [10, 0, 0, 11, 0, 0, 128, 255, 0, 154, 172];
        let result = NbtReader::new(&data).parse_root();
        assert!(result.is_err());
    }

    #[test]
    fn parse_root_rejects_oversized_list_length_without_oom() {
        // Reproducer from fuzz_nbt_root OOM:
        // root compound, unnamed LIST with huge declared length.
        let data = [10, 0, 0, 9, 0, 3, 0, 0, 1, 0, 10, 0, 4, 0];
        let result = NbtReader::new(&data).parse_root();
        assert!(result.is_err());
    }

    #[test]
    fn parse_chunk_selective_skips_wrong_type_for_xpos() {
        // Root compound:
        // xPos as TAG_STRING (wrong type), then end.
        let data = [
            TAG_COMPOUND,
            0,
            0, // root name ""
            TAG_STRING,
            0,
            4,
            b'x',
            b'P',
            b'o',
            b's', // field name
            0,
            3,
            b'b',
            b'a',
            b'd', // string payload
            TAG_END,
        ];

        let chunk = NbtReader::new(&data)
            .parse_chunk_selective()
            .expect("selective parser should skip mismatched type");
        assert_eq!(chunk.x_pos, 0);
        assert_eq!(chunk.z_pos, 0);
        assert!(chunk.sections.is_empty());
    }

    #[test]
    fn parse_chunk_selective_skips_wrong_type_for_sections() {
        // Root compound:
        // sections as TAG_STRING (wrong type), then end.
        let data = [
            TAG_COMPOUND,
            0,
            0, // root name ""
            TAG_STRING,
            0,
            8,
            b's',
            b'e',
            b'c',
            b't',
            b'i',
            b'o',
            b'n',
            b's', // field name
            0,
            3,
            b'b',
            b'a',
            b'd', // string payload
            TAG_END,
        ];

        let chunk = NbtReader::new(&data)
            .parse_chunk_selective()
            .expect("selective parser should skip mismatched sections type");
        assert!(chunk.sections.is_empty());
        assert!(chunk.heightmap_raw.is_empty());
    }
}
