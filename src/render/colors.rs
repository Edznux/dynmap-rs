use ahash::AHashMap;

/// Block name → RGBA color mapping.
pub struct BlockColors {
    /// Exact match: full block name → [R, G, B, A]
    exact: AHashMap<String, [u8; 4]>,
}

impl BlockColors {
    pub fn new() -> Self {
        let mut exact = AHashMap::new();
        Self::add_vanilla_colors(&mut exact);
        Self { exact }
    }

    /// Merge texture-extracted colors (takes priority over hardcoded).
    pub fn merge_extracted(&mut self, extracted: AHashMap<String, [u8; 4]>) {
        for (k, v) in extracted {
            self.exact.insert(k, v);
        }
    }

    /// Look up the color for a block name.
    pub fn get(&self, name: &str) -> [u8; 4] {
        // 1. Exact match
        if let Some(c) = self.exact.get(name) {
            return *c;
        }

        // 2. Suffix heuristic
        if let Some(c) = Self::suffix_heuristic(name) {
            return c;
        }

        // 3. Namespace hash
        Self::namespace_color(name)
    }

    /// Get color for water overlay.
    pub fn water_color() -> [u8; 4] {
        [63, 118, 228, 180]
    }

    fn suffix_heuristic(name: &str) -> Option<[u8; 4]> {
        let block = name.split(':').next_back().unwrap_or(name);

        if block.ends_with("_ore") || block.ends_with("_ore_block") {
            return Some([136, 136, 136, 255]);
        }
        if block.ends_with("_log") || block.ends_with("_wood") || block.ends_with("_stem") {
            return Some([141, 110, 71, 255]);
        }
        if block.ends_with("_leaves") {
            return Some([59, 122, 30, 255]);
        }
        if block.ends_with("_planks") {
            return Some([185, 148, 95, 255]);
        }
        if block.ends_with("_slab") {
            return Some([160, 160, 160, 255]);
        }
        if block.ends_with("_stairs") {
            return Some([160, 160, 160, 255]);
        }
        if block.ends_with("_fence") || block.ends_with("_fence_gate") {
            return Some([185, 148, 95, 255]);
        }
        if block.ends_with("_door") || block.ends_with("_trapdoor") {
            return Some([185, 148, 95, 255]);
        }
        if block.ends_with("_wall") {
            return Some([136, 136, 136, 255]);
        }
        if block.ends_with("_bricks") || block.ends_with("_brick") {
            return Some([150, 97, 75, 255]);
        }
        if block.ends_with("_wool") {
            return Some([220, 220, 220, 255]);
        }
        if block.ends_with("_carpet") {
            return Some([220, 220, 220, 255]);
        }
        if block.ends_with("_concrete") {
            return Some([120, 120, 120, 255]);
        }
        if block.ends_with("_concrete_powder") {
            return Some([150, 150, 130, 255]);
        }
        if block.ends_with("_terracotta") {
            return Some([152, 94, 67, 255]);
        }
        if block.ends_with("_glazed_terracotta") {
            return Some([152, 94, 67, 255]);
        }
        if block.ends_with("_glass") || block.ends_with("_glass_pane") {
            return Some([200, 220, 240, 100]);
        }
        if block.ends_with("_coral") || block.ends_with("_coral_block") || block.ends_with("_coral_fan") {
            return Some([200, 100, 120, 255]);
        }
        if block.ends_with("_button") || block.ends_with("_pressure_plate") {
            return Some([160, 160, 160, 200]);
        }
        if block.ends_with("_sapling") || block.ends_with("_bush") {
            return Some([50, 120, 50, 200]);
        }
        if block.contains("sand") {
            return Some([219, 207, 163, 255]);
        }
        if block.contains("dirt") || block.contains("mud") {
            return Some([134, 96, 67, 255]);
        }
        if block.contains("stone") && !block.contains("sand") {
            return Some([125, 125, 125, 255]);
        }
        if block.contains("deepslate") {
            return Some([80, 80, 85, 255]);
        }
        if block.contains("copper") {
            return Some([192, 107, 79, 255]);
        }
        if block.contains("iron") {
            return Some([200, 200, 200, 255]);
        }
        if block.contains("gold") {
            return Some([249, 236, 79, 255]);
        }
        if block.contains("diamond") {
            return Some([93, 236, 213, 255]);
        }
        if block.contains("emerald") {
            return Some([17, 160, 54, 255]);
        }
        if block.contains("lapis") {
            return Some([38, 67, 156, 255]);
        }
        if block.contains("redstone") {
            return Some([170, 26, 6, 255]);
        }
        if block.contains("nether") && !block.contains("portal") {
            return Some([100, 37, 37, 255]);
        }
        if block.contains("end_stone") {
            return Some([219, 222, 158, 255]);
        }
        if block.contains("obsidian") {
            return Some([20, 18, 30, 255]);
        }
        if block.contains("ice") {
            return Some([145, 183, 253, 200]);
        }
        if block.contains("snow") {
            return Some([249, 254, 254, 255]);
        }
        if block.contains("flower") || block.contains("tulip") || block.contains("rose")
            || block.contains("daisy") || block.contains("orchid") || block.contains("allium")
            || block.contains("cornflower") || block.contains("lily")
        {
            return Some([100, 160, 60, 200]);
        }
        if block.contains("torch") || block.contains("lantern") || block.contains("lamp") {
            return Some([255, 216, 100, 255]);
        }
        if block.contains("glass") {
            return Some([200, 220, 240, 100]);
        }

        None
    }

    fn namespace_color(name: &str) -> [u8; 4] {
        let ns = name.split(':').next().unwrap_or("unknown");
        let mut hash: u32 = 5381;
        for b in ns.bytes() {
            hash = hash.wrapping_mul(33).wrapping_add(b as u32);
        }
        // Generate a pastel-ish color from the hash
        let h = (hash % 360) as f64;
        let s = 0.5;
        let l = 0.6;
        let (r, g, b) = hsl_to_rgb(h, s, l);
        [r, g, b, 255]
    }

    fn add_vanilla_colors(map: &mut AHashMap<String, [u8; 4]>) {
        let entries: &[(&str, [u8; 4])] = &[
            // Terrain
            ("minecraft:grass_block", [124, 189, 73, 255]),
            ("minecraft:dirt", [134, 96, 67, 255]),
            ("minecraft:coarse_dirt", [119, 85, 59, 255]),
            ("minecraft:rooted_dirt", [121, 90, 62, 255]),
            ("minecraft:podzol", [91, 63, 24, 255]),
            ("minecraft:mycelium", [111, 99, 107, 255]),
            ("minecraft:farmland", [110, 78, 50, 255]),
            ("minecraft:dirt_path", [148, 121, 65, 255]),
            ("minecraft:mud", [60, 57, 61, 255]),
            ("minecraft:muddy_mangrove_roots", [68, 60, 46, 255]),
            ("minecraft:packed_mud", [142, 107, 80, 255]),
            ("minecraft:clay", [160, 166, 179, 255]),
            ("minecraft:gravel", [131, 127, 126, 255]),
            ("minecraft:sand", [219, 207, 163, 255]),
            ("minecraft:red_sand", [190, 102, 33, 255]),
            ("minecraft:sandstone", [216, 203, 155, 255]),
            ("minecraft:red_sandstone", [186, 99, 29, 255]),
            ("minecraft:soul_sand", [81, 62, 50, 255]),
            ("minecraft:soul_soil", [75, 57, 46, 255]),

            // Stone types
            ("minecraft:stone", [125, 125, 125, 255]),
            ("minecraft:cobblestone", [127, 127, 127, 255]),
            ("minecraft:mossy_cobblestone", [110, 127, 95, 255]),
            ("minecraft:smooth_stone", [158, 158, 158, 255]),
            ("minecraft:stone_bricks", [122, 122, 122, 255]),
            ("minecraft:mossy_stone_bricks", [115, 122, 100, 255]),
            ("minecraft:cracked_stone_bricks", [118, 118, 118, 255]),
            ("minecraft:chiseled_stone_bricks", [120, 120, 120, 255]),
            ("minecraft:granite", [149, 103, 85, 255]),
            ("minecraft:polished_granite", [154, 106, 89, 255]),
            ("minecraft:diorite", [188, 188, 189, 255]),
            ("minecraft:polished_diorite", [192, 193, 194, 255]),
            ("minecraft:andesite", [136, 136, 136, 255]),
            ("minecraft:polished_andesite", [132, 135, 133, 255]),
            ("minecraft:calcite", [223, 224, 220, 255]),
            ("minecraft:tuff", [108, 109, 102, 255]),
            ("minecraft:dripstone_block", [134, 107, 92, 255]),

            // Deepslate
            ("minecraft:deepslate", [80, 80, 85, 255]),
            ("minecraft:cobbled_deepslate", [77, 77, 80, 255]),
            ("minecraft:polished_deepslate", [72, 72, 75, 255]),
            ("minecraft:deepslate_bricks", [70, 70, 72, 255]),
            ("minecraft:deepslate_tiles", [54, 54, 56, 255]),
            ("minecraft:chiseled_deepslate", [54, 54, 56, 255]),
            ("minecraft:cracked_deepslate_bricks", [65, 65, 67, 255]),
            ("minecraft:cracked_deepslate_tiles", [52, 52, 54, 255]),
            ("minecraft:reinforced_deepslate", [55, 60, 55, 255]),

            // Wood: Oak
            ("minecraft:oak_log", [109, 85, 50, 255]),
            ("minecraft:oak_planks", [162, 130, 78, 255]),
            ("minecraft:oak_leaves", [59, 122, 30, 255]),
            ("minecraft:oak_wood", [109, 85, 50, 255]),
            ("minecraft:stripped_oak_log", [177, 144, 86, 255]),
            ("minecraft:stripped_oak_wood", [177, 144, 86, 255]),

            // Wood: Spruce
            ("minecraft:spruce_log", [58, 37, 16, 255]),
            ("minecraft:spruce_planks", [114, 84, 48, 255]),
            ("minecraft:spruce_leaves", [50, 81, 50, 255]),
            ("minecraft:spruce_wood", [58, 37, 16, 255]),
            ("minecraft:stripped_spruce_log", [115, 89, 52, 255]),
            ("minecraft:stripped_spruce_wood", [115, 89, 52, 255]),

            // Wood: Birch
            ("minecraft:birch_log", [216, 215, 210, 255]),
            ("minecraft:birch_planks", [192, 175, 121, 255]),
            ("minecraft:birch_leaves", [80, 121, 43, 255]),
            ("minecraft:birch_wood", [216, 215, 210, 255]),
            ("minecraft:stripped_birch_log", [196, 176, 118, 255]),
            ("minecraft:stripped_birch_wood", [196, 176, 118, 255]),

            // Wood: Jungle
            ("minecraft:jungle_log", [85, 68, 25, 255]),
            ("minecraft:jungle_planks", [160, 115, 80, 255]),
            ("minecraft:jungle_leaves", [53, 128, 22, 255]),
            ("minecraft:jungle_wood", [85, 68, 25, 255]),
            ("minecraft:stripped_jungle_log", [171, 132, 84, 255]),
            ("minecraft:stripped_jungle_wood", [171, 132, 84, 255]),

            // Wood: Acacia
            ("minecraft:acacia_log", [103, 96, 86, 255]),
            ("minecraft:acacia_planks", [168, 90, 50, 255]),
            ("minecraft:acacia_leaves", [71, 118, 21, 255]),
            ("minecraft:acacia_wood", [103, 96, 86, 255]),
            ("minecraft:stripped_acacia_log", [174, 92, 59, 255]),
            ("minecraft:stripped_acacia_wood", [174, 92, 59, 255]),

            // Wood: Dark Oak
            ("minecraft:dark_oak_log", [60, 46, 26, 255]),
            ("minecraft:dark_oak_planks", [66, 43, 20, 255]),
            ("minecraft:dark_oak_leaves", [40, 82, 13, 255]),
            ("minecraft:dark_oak_wood", [60, 46, 26, 255]),
            ("minecraft:stripped_dark_oak_log", [96, 76, 49, 255]),
            ("minecraft:stripped_dark_oak_wood", [96, 76, 49, 255]),

            // Wood: Mangrove
            ("minecraft:mangrove_log", [84, 56, 31, 255]),
            ("minecraft:mangrove_planks", [117, 54, 48, 255]),
            ("minecraft:mangrove_leaves", [55, 110, 25, 255]),
            ("minecraft:mangrove_wood", [84, 56, 31, 255]),
            ("minecraft:mangrove_roots", [59, 46, 31, 255]),
            ("minecraft:stripped_mangrove_log", [114, 53, 44, 255]),
            ("minecraft:stripped_mangrove_wood", [114, 53, 44, 255]),

            // Wood: Cherry
            ("minecraft:cherry_log", [53, 27, 37, 255]),
            ("minecraft:cherry_planks", [226, 178, 172, 255]),
            ("minecraft:cherry_leaves", [233, 177, 210, 255]),
            ("minecraft:cherry_wood", [53, 27, 37, 255]),
            ("minecraft:stripped_cherry_log", [215, 145, 148, 255]),
            ("minecraft:stripped_cherry_wood", [215, 145, 148, 255]),

            // Wood: Bamboo
            ("minecraft:bamboo_block", [128, 140, 45, 255]),
            ("minecraft:bamboo_planks", [194, 173, 82, 255]),
            ("minecraft:bamboo_mosaic", [190, 170, 78, 255]),
            ("minecraft:stripped_bamboo_block", [186, 167, 78, 255]),
            ("minecraft:bamboo", [92, 126, 24, 255]),

            // Wood: Crimson/Warped (Nether)
            ("minecraft:crimson_stem", [92, 25, 29, 255]),
            ("minecraft:crimson_planks", [101, 48, 70, 255]),
            ("minecraft:crimson_hyphae", [92, 25, 29, 255]),
            ("minecraft:stripped_crimson_stem", [137, 57, 90, 255]),
            ("minecraft:stripped_crimson_hyphae", [137, 57, 90, 255]),
            ("minecraft:warped_stem", [58, 58, 77, 255]),
            ("minecraft:warped_planks", [43, 104, 99, 255]),
            ("minecraft:warped_hyphae", [58, 58, 77, 255]),
            ("minecraft:stripped_warped_stem", [57, 150, 147, 255]),
            ("minecraft:stripped_warped_hyphae", [57, 150, 147, 255]),
            ("minecraft:nether_wart_block", [114, 2, 2, 255]),
            ("minecraft:warped_wart_block", [22, 119, 121, 255]),
            ("minecraft:shroomlight", [240, 146, 70, 255]),

            // Ores
            ("minecraft:coal_ore", [105, 105, 105, 255]),
            ("minecraft:deepslate_coal_ore", [74, 74, 76, 255]),
            ("minecraft:iron_ore", [136, 129, 122, 255]),
            ("minecraft:deepslate_iron_ore", [106, 99, 92, 255]),
            ("minecraft:copper_ore", [124, 125, 120, 255]),
            ("minecraft:deepslate_copper_ore", [94, 95, 90, 255]),
            ("minecraft:gold_ore", [143, 140, 125, 255]),
            ("minecraft:deepslate_gold_ore", [113, 110, 95, 255]),
            ("minecraft:redstone_ore", [140, 109, 109, 255]),
            ("minecraft:deepslate_redstone_ore", [110, 79, 79, 255]),
            ("minecraft:emerald_ore", [108, 136, 115, 255]),
            ("minecraft:deepslate_emerald_ore", [78, 106, 85, 255]),
            ("minecraft:lapis_ore", [100, 115, 145, 255]),
            ("minecraft:deepslate_lapis_ore", [70, 85, 115, 255]),
            ("minecraft:diamond_ore", [121, 141, 140, 255]),
            ("minecraft:deepslate_diamond_ore", [91, 111, 110, 255]),
            ("minecraft:nether_gold_ore", [115, 54, 42, 255]),
            ("minecraft:nether_quartz_ore", [117, 65, 62, 255]),
            ("minecraft:ancient_debris", [100, 70, 60, 255]),

            // Mineral blocks
            ("minecraft:coal_block", [16, 15, 15, 255]),
            ("minecraft:raw_iron_block", [166, 136, 107, 255]),
            ("minecraft:iron_block", [220, 220, 220, 255]),
            ("minecraft:raw_copper_block", [154, 105, 79, 255]),
            ("minecraft:copper_block", [192, 107, 79, 255]),
            ("minecraft:exposed_copper", [161, 125, 103, 255]),
            ("minecraft:weathered_copper", [108, 153, 110, 255]),
            ("minecraft:oxidized_copper", [82, 162, 132, 255]),
            ("minecraft:raw_gold_block", [221, 169, 46, 255]),
            ("minecraft:gold_block", [246, 208, 61, 255]),
            ("minecraft:redstone_block", [170, 26, 6, 255]),
            ("minecraft:emerald_block", [42, 176, 68, 255]),
            ("minecraft:lapis_block", [30, 67, 140, 255]),
            ("minecraft:diamond_block", [98, 237, 228, 255]),
            ("minecraft:netherite_block", [66, 61, 63, 255]),
            ("minecraft:amethyst_block", [133, 97, 191, 255]),

            // Nether blocks
            ("minecraft:netherrack", [97, 38, 38, 255]),
            ("minecraft:nether_bricks", [44, 22, 26, 255]),
            ("minecraft:red_nether_bricks", [69, 7, 9, 255]),
            ("minecraft:basalt", [72, 72, 78, 255]),
            ("minecraft:polished_basalt", [88, 88, 92, 255]),
            ("minecraft:smooth_basalt", [72, 72, 72, 255]),
            ("minecraft:blackstone", [42, 36, 41, 255]),
            ("minecraft:polished_blackstone", [53, 48, 56, 255]),
            ("minecraft:polished_blackstone_bricks", [48, 42, 49, 255]),
            ("minecraft:gilded_blackstone", [55, 42, 38, 255]),
            ("minecraft:crying_obsidian", [32, 10, 60, 255]),
            ("minecraft:glowstone", [171, 131, 84, 255]),
            ("minecraft:magma_block", [142, 63, 31, 255]),

            // End blocks
            ("minecraft:end_stone", [219, 222, 158, 255]),
            ("minecraft:end_stone_bricks", [218, 224, 162, 255]),
            ("minecraft:purpur_block", [169, 125, 169, 255]),
            ("minecraft:purpur_pillar", [171, 129, 171, 255]),

            // Water and lava
            ("minecraft:water", [63, 118, 228, 180]),
            ("minecraft:lava", [207, 92, 15, 255]),

            // Ice/Snow
            ("minecraft:ice", [145, 183, 253, 200]),
            ("minecraft:packed_ice", [141, 180, 250, 255]),
            ("minecraft:blue_ice", [116, 167, 253, 255]),
            ("minecraft:frosted_ice", [155, 193, 253, 200]),
            ("minecraft:snow_block", [249, 254, 254, 255]),
            ("minecraft:snow", [249, 254, 254, 255]),
            ("minecraft:powder_snow", [248, 253, 253, 255]),

            // Obsidian
            ("minecraft:obsidian", [20, 18, 30, 255]),

            // Terracotta (unglazed)
            ("minecraft:terracotta", [152, 94, 67, 255]),
            ("minecraft:white_terracotta", [209, 178, 161, 255]),
            ("minecraft:orange_terracotta", [161, 83, 37, 255]),
            ("minecraft:magenta_terracotta", [149, 88, 108, 255]),
            ("minecraft:light_blue_terracotta", [113, 108, 137, 255]),
            ("minecraft:yellow_terracotta", [186, 133, 35, 255]),
            ("minecraft:lime_terracotta", [103, 117, 52, 255]),
            ("minecraft:pink_terracotta", [161, 78, 78, 255]),
            ("minecraft:gray_terracotta", [57, 42, 35, 255]),
            ("minecraft:light_gray_terracotta", [135, 106, 97, 255]),
            ("minecraft:cyan_terracotta", [86, 91, 91, 255]),
            ("minecraft:purple_terracotta", [118, 70, 86, 255]),
            ("minecraft:blue_terracotta", [74, 59, 91, 255]),
            ("minecraft:brown_terracotta", [77, 51, 35, 255]),
            ("minecraft:green_terracotta", [76, 83, 42, 255]),
            ("minecraft:red_terracotta", [143, 61, 46, 255]),
            ("minecraft:black_terracotta", [37, 22, 16, 255]),

            // Concrete
            ("minecraft:white_concrete", [207, 213, 214, 255]),
            ("minecraft:orange_concrete", [224, 97, 0, 255]),
            ("minecraft:magenta_concrete", [169, 48, 159, 255]),
            ("minecraft:light_blue_concrete", [35, 137, 198, 255]),
            ("minecraft:yellow_concrete", [240, 175, 21, 255]),
            ("minecraft:lime_concrete", [94, 168, 24, 255]),
            ("minecraft:pink_concrete", [213, 101, 142, 255]),
            ("minecraft:gray_concrete", [54, 57, 61, 255]),
            ("minecraft:light_gray_concrete", [125, 125, 115, 255]),
            ("minecraft:cyan_concrete", [21, 119, 136, 255]),
            ("minecraft:purple_concrete", [100, 31, 156, 255]),
            ("minecraft:blue_concrete", [44, 46, 143, 255]),
            ("minecraft:brown_concrete", [96, 59, 31, 255]),
            ("minecraft:green_concrete", [73, 91, 36, 255]),
            ("minecraft:red_concrete", [142, 32, 32, 255]),
            ("minecraft:black_concrete", [8, 10, 15, 255]),

            // Wool
            ("minecraft:white_wool", [233, 236, 236, 255]),
            ("minecraft:orange_wool", [240, 118, 19, 255]),
            ("minecraft:magenta_wool", [189, 68, 179, 255]),
            ("minecraft:light_blue_wool", [58, 175, 217, 255]),
            ("minecraft:yellow_wool", [248, 197, 39, 255]),
            ("minecraft:lime_wool", [112, 185, 25, 255]),
            ("minecraft:pink_wool", [237, 141, 172, 255]),
            ("minecraft:gray_wool", [62, 68, 71, 255]),
            ("minecraft:light_gray_wool", [142, 142, 134, 255]),
            ("minecraft:cyan_wool", [21, 137, 145, 255]),
            ("minecraft:purple_wool", [121, 42, 172, 255]),
            ("minecraft:blue_wool", [53, 57, 157, 255]),
            ("minecraft:brown_wool", [114, 71, 40, 255]),
            ("minecraft:green_wool", [84, 109, 27, 255]),
            ("minecraft:red_wool", [160, 39, 34, 255]),
            ("minecraft:black_wool", [20, 21, 25, 255]),

            // Plants and crops
            ("minecraft:tall_grass", [100, 170, 50, 200]),
            ("minecraft:short_grass", [100, 170, 50, 200]),
            ("minecraft:fern", [85, 145, 40, 200]),
            ("minecraft:large_fern", [85, 145, 40, 200]),
            ("minecraft:dead_bush", [118, 89, 42, 200]),
            ("minecraft:seagrass", [45, 110, 30, 200]),
            ("minecraft:tall_seagrass", [45, 110, 30, 200]),
            ("minecraft:kelp", [80, 130, 50, 200]),
            ("minecraft:kelp_plant", [80, 130, 50, 200]),
            ("minecraft:sugar_cane", [149, 199, 96, 255]),
            ("minecraft:cactus", [85, 127, 43, 255]),
            ("minecraft:vine", [60, 120, 30, 160]),
            ("minecraft:lily_pad", [33, 81, 12, 255]),
            ("minecraft:moss_block", [89, 109, 45, 255]),
            ("minecraft:moss_carpet", [89, 109, 45, 255]),
            ("minecraft:azalea_leaves", [75, 105, 35, 255]),
            ("minecraft:flowering_azalea_leaves", [90, 110, 45, 255]),
            ("minecraft:spore_blossom", [210, 100, 160, 200]),
            ("minecraft:dripleaf", [77, 120, 40, 200]),
            ("minecraft:big_dripleaf", [77, 120, 40, 200]),
            ("minecraft:small_dripleaf", [77, 120, 40, 200]),
            ("minecraft:hanging_roots", [147, 120, 89, 200]),
            ("minecraft:glow_lichen", [100, 132, 100, 160]),
            ("minecraft:sculk", [12, 32, 42, 255]),
            ("minecraft:sculk_vein", [8, 28, 38, 160]),
            ("minecraft:sculk_catalyst", [14, 36, 46, 255]),
            ("minecraft:sculk_sensor", [7, 54, 63, 255]),
            ("minecraft:sculk_shrieker", [12, 48, 55, 255]),

            // Flowers
            ("minecraft:dandelion", [100, 170, 50, 200]),
            ("minecraft:poppy", [100, 170, 50, 200]),
            ("minecraft:blue_orchid", [100, 170, 50, 200]),
            ("minecraft:allium", [100, 170, 50, 200]),
            ("minecraft:azure_bluet", [100, 170, 50, 200]),
            ("minecraft:red_tulip", [100, 170, 50, 200]),
            ("minecraft:orange_tulip", [100, 170, 50, 200]),
            ("minecraft:white_tulip", [100, 170, 50, 200]),
            ("minecraft:pink_tulip", [100, 170, 50, 200]),
            ("minecraft:oxeye_daisy", [100, 170, 50, 200]),
            ("minecraft:cornflower", [100, 170, 50, 200]),
            ("minecraft:lily_of_the_valley", [100, 170, 50, 200]),
            ("minecraft:wither_rose", [100, 170, 50, 200]),
            ("minecraft:sunflower", [100, 170, 50, 200]),
            ("minecraft:lilac", [100, 170, 50, 200]),
            ("minecraft:rose_bush", [100, 170, 50, 200]),
            ("minecraft:peony", [100, 170, 50, 200]),
            ("minecraft:torchflower", [100, 170, 50, 200]),
            ("minecraft:pitcher_plant", [100, 170, 50, 200]),

            // Mushrooms
            ("minecraft:brown_mushroom_block", [150, 110, 82, 255]),
            ("minecraft:red_mushroom_block", [200, 45, 40, 255]),
            ("minecraft:mushroom_stem", [203, 196, 185, 255]),
            ("minecraft:brown_mushroom", [150, 110, 82, 200]),
            ("minecraft:red_mushroom", [200, 45, 40, 200]),

            // Misc blocks
            ("minecraft:bedrock", [85, 85, 85, 255]),
            ("minecraft:cobweb", [228, 233, 234, 160]),
            ("minecraft:torch", [255, 216, 100, 200]),
            ("minecraft:wall_torch", [255, 216, 100, 200]),
            ("minecraft:fire", [216, 139, 39, 200]),
            ("minecraft:soul_fire", [75, 195, 218, 200]),
            ("minecraft:soul_torch", [75, 195, 218, 200]),
            ("minecraft:soul_wall_torch", [75, 195, 218, 200]),
            ("minecraft:soul_lantern", [75, 195, 218, 255]),
            ("minecraft:lantern", [200, 151, 75, 255]),
            ("minecraft:chain", [55, 60, 70, 200]),
            ("minecraft:glass", [200, 220, 240, 80]),
            ("minecraft:glass_pane", [200, 220, 240, 80]),
            ("minecraft:tinted_glass", [38, 22, 38, 160]),
            ("minecraft:bookshelf", [109, 85, 50, 255]),
            ("minecraft:chiseled_bookshelf", [109, 85, 50, 255]),
            ("minecraft:crafting_table", [129, 88, 47, 255]),
            ("minecraft:furnace", [125, 125, 125, 255]),
            ("minecraft:chest", [162, 130, 78, 255]),
            ("minecraft:ender_chest", [35, 55, 55, 255]),
            ("minecraft:barrel", [129, 100, 62, 255]),
            ("minecraft:anvil", [68, 68, 68, 255]),
            ("minecraft:enchanting_table", [50, 12, 12, 255]),
            ("minecraft:brewing_stand", [120, 100, 50, 200]),
            ("minecraft:cauldron", [60, 60, 60, 255]),
            ("minecraft:beacon", [118, 221, 215, 255]),
            ("minecraft:bell", [205, 175, 55, 255]),
            ("minecraft:lectern", [173, 136, 78, 255]),
            ("minecraft:composter", [104, 79, 37, 255]),
            ("minecraft:smoker", [100, 100, 100, 255]),
            ("minecraft:blast_furnace", [100, 100, 100, 255]),
            ("minecraft:cartography_table", [85, 65, 38, 255]),
            ("minecraft:fletching_table", [185, 166, 118, 255]),
            ("minecraft:smithing_table", [51, 51, 60, 255]),
            ("minecraft:stonecutter", [140, 140, 140, 255]),
            ("minecraft:grindstone", [140, 140, 140, 255]),
            ("minecraft:loom", [152, 120, 80, 255]),
            ("minecraft:hay_block", [166, 145, 30, 255]),
            ("minecraft:honey_block", [236, 161, 43, 200]),
            ("minecraft:honeycomb_block", [229, 148, 29, 255]),
            ("minecraft:slime_block", [110, 190, 78, 160]),
            ("minecraft:dried_kelp_block", [50, 57, 38, 255]),
            ("minecraft:bone_block", [209, 204, 182, 255]),
            ("minecraft:sponge", [195, 192, 74, 255]),
            ("minecraft:wet_sponge", [171, 181, 70, 255]),
            ("minecraft:melon", [111, 145, 30, 255]),
            ("minecraft:pumpkin", [198, 118, 24, 255]),
            ("minecraft:carved_pumpkin", [198, 118, 24, 255]),
            ("minecraft:jack_o_lantern", [198, 118, 24, 255]),
            ("minecraft:sea_lantern", [172, 199, 190, 255]),
            ("minecraft:prismarine", [99, 156, 151, 255]),
            ("minecraft:prismarine_bricks", [99, 171, 158, 255]),
            ("minecraft:dark_prismarine", [51, 91, 75, 255]),
            ("minecraft:conduit", [155, 135, 115, 255]),
            ("minecraft:target", [227, 180, 170, 255]),
            ("minecraft:tnt", [219, 68, 52, 255]),
            ("minecraft:respawn_anchor", [35, 11, 54, 255]),
            ("minecraft:lodestone", [146, 146, 152, 255]),
            ("minecraft:lightning_rod", [200, 127, 88, 255]),

            // Redstone
            ("minecraft:redstone_wire", [170, 26, 6, 200]),
            ("minecraft:redstone_torch", [170, 26, 6, 200]),
            ("minecraft:redstone_wall_torch", [170, 26, 6, 200]),
            ("minecraft:redstone_lamp", [150, 100, 50, 255]),
            ("minecraft:repeater", [155, 145, 140, 255]),
            ("minecraft:comparator", [155, 145, 140, 255]),
            ("minecraft:piston", [155, 145, 120, 255]),
            ("minecraft:sticky_piston", [120, 145, 80, 255]),
            ("minecraft:observer", [100, 100, 100, 255]),
            ("minecraft:dropper", [100, 100, 100, 255]),
            ("minecraft:dispenser", [100, 100, 100, 255]),
            ("minecraft:hopper", [68, 68, 68, 255]),
            ("minecraft:note_block", [100, 70, 50, 255]),
            ("minecraft:jukebox", [100, 70, 50, 255]),
            ("minecraft:tripwire_hook", [150, 140, 130, 200]),
            ("minecraft:lever", [100, 100, 100, 200]),
            ("minecraft:daylight_detector", [185, 166, 136, 255]),

            // Rails
            ("minecraft:rail", [140, 130, 110, 200]),
            ("minecraft:powered_rail", [170, 150, 30, 200]),
            ("minecraft:detector_rail", [130, 110, 100, 200]),
            ("minecraft:activator_rail", [130, 60, 60, 200]),

            // Signs, banners, heads (thin blocks, semi-transparent)
            ("minecraft:oak_sign", [162, 130, 78, 200]),
            ("minecraft:spruce_sign", [114, 84, 48, 200]),
            ("minecraft:birch_sign", [192, 175, 121, 200]),
            ("minecraft:jungle_sign", [160, 115, 80, 200]),
            ("minecraft:acacia_sign", [168, 90, 50, 200]),
            ("minecraft:dark_oak_sign", [66, 43, 20, 200]),
            ("minecraft:mangrove_sign", [117, 54, 48, 200]),
            ("minecraft:cherry_sign", [226, 178, 172, 200]),
            ("minecraft:bamboo_sign", [194, 173, 82, 200]),
            ("minecraft:crimson_sign", [101, 48, 70, 200]),
            ("minecraft:warped_sign", [43, 104, 99, 200]),

            // Beds (top color only)
            ("minecraft:white_bed", [233, 236, 236, 255]),
            ("minecraft:red_bed", [160, 39, 34, 255]),

            // Air types
            ("minecraft:air", [0, 0, 0, 0]),
            ("minecraft:cave_air", [0, 0, 0, 0]),
            ("minecraft:void_air", [0, 0, 0, 0]),
            ("minecraft:barrier", [0, 0, 0, 0]),
            ("minecraft:light", [0, 0, 0, 0]),
            ("minecraft:structure_void", [0, 0, 0, 0]),

            // Crops (semi-transparent)
            ("minecraft:wheat", [180, 170, 50, 200]),
            ("minecraft:carrots", [220, 130, 20, 200]),
            ("minecraft:potatoes", [190, 170, 50, 200]),
            ("minecraft:beetroots", [140, 50, 40, 200]),
            ("minecraft:sweet_berry_bush", [80, 120, 50, 200]),
            ("minecraft:cocoa", [130, 80, 30, 200]),
            ("minecraft:nether_wart", [114, 2, 2, 200]),

            // Copper variants
            ("minecraft:cut_copper", [192, 107, 79, 255]),
            ("minecraft:exposed_cut_copper", [161, 125, 103, 255]),
            ("minecraft:weathered_cut_copper", [108, 153, 110, 255]),
            ("minecraft:oxidized_cut_copper", [82, 162, 132, 255]),
            ("minecraft:waxed_copper_block", [192, 107, 79, 255]),
            ("minecraft:waxed_exposed_copper", [161, 125, 103, 255]),
            ("minecraft:waxed_weathered_copper", [108, 153, 110, 255]),
            ("minecraft:waxed_oxidized_copper", [82, 162, 132, 255]),
            ("minecraft:copper_grate", [180, 100, 72, 200]),
            ("minecraft:copper_bulb", [192, 107, 79, 255]),
            ("minecraft:copper_door", [192, 107, 79, 255]),
            ("minecraft:copper_trapdoor", [192, 107, 79, 255]),
            ("minecraft:chiseled_copper", [192, 107, 79, 255]),

            // Quartz
            ("minecraft:quartz_block", [235, 229, 222, 255]),
            ("minecraft:smooth_quartz", [235, 229, 222, 255]),
            ("minecraft:quartz_bricks", [232, 226, 218, 255]),
            ("minecraft:quartz_pillar", [235, 230, 224, 255]),
            ("minecraft:chiseled_quartz_block", [231, 226, 218, 255]),

            // Stained glass (semi-transparent)
            ("minecraft:white_stained_glass", [255, 255, 255, 80]),
            ("minecraft:orange_stained_glass", [216, 127, 51, 80]),
            ("minecraft:magenta_stained_glass", [178, 76, 216, 80]),
            ("minecraft:light_blue_stained_glass", [102, 153, 216, 80]),
            ("minecraft:yellow_stained_glass", [229, 229, 51, 80]),
            ("minecraft:lime_stained_glass", [127, 204, 25, 80]),
            ("minecraft:pink_stained_glass", [242, 127, 165, 80]),
            ("minecraft:gray_stained_glass", [76, 76, 76, 80]),
            ("minecraft:light_gray_stained_glass", [153, 153, 153, 80]),
            ("minecraft:cyan_stained_glass", [76, 127, 153, 80]),
            ("minecraft:purple_stained_glass", [127, 63, 178, 80]),
            ("minecraft:blue_stained_glass", [51, 76, 178, 80]),
            ("minecraft:brown_stained_glass", [102, 76, 51, 80]),
            ("minecraft:green_stained_glass", [102, 127, 51, 80]),
            ("minecraft:red_stained_glass", [153, 51, 51, 80]),
            ("minecraft:black_stained_glass", [25, 25, 25, 80]),
        ];

        for (name, color) in entries {
            map.insert(name.to_string(), *color);
        }
    }
}

impl Default for BlockColors {
    fn default() -> Self {
        Self::new()
    }
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let h2 = h / 60.0;
    let x = c * (1.0 - (h2 % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match h2 as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    (
        ((r1 + m) * 255.0) as u8,
        ((g1 + m) * 255.0) as u8,
        ((b1 + m) * 255.0) as u8,
    )
}
