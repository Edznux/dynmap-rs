#![no_main]

use dynmaprs::io::production::ProductionIo;
use dynmaprs::world::chunk::Chunk;
use dynmaprs::world::region::Region;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let region = match Region::from_bytes(0, 0, data.to_vec()) {
        Ok(region) => region,
        Err(_) => return,
    };

    let io = ProductionIo;
    let mut chunk_buf = Vec::new();

    // Probe a bounded set of chunk slots for throughput-friendly fuzzing.
    const SLOTS: [(usize, usize); 6] = [(0, 0), (31, 31), (15, 15), (8, 23), (23, 8), (7, 7)];

    for (x, z) in SLOTS {
        let _ = region.get_chunk_data(&io, x, z);
        if let Ok(true) = region.decompress_chunk_into(&io, x, z, &mut chunk_buf) {
            let _ = Chunk::parse(&chunk_buf);
        }
    }
});
