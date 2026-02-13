#![no_main]

use dynmaprs::nbt::NbtReader;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = NbtReader::new(data).parse_chunk_selective();
});
