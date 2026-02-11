/// A block state: namespace:name + optional properties.
/// Borrows string data from the decompressed chunk NBT buffer.
#[derive(Debug, Clone)]
pub struct BlockState<'a> {
    pub name: &'a str,
    pub properties: Vec<(&'a str, &'a str)>,
}

impl<'a> BlockState<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            properties: Vec::new(),
        }
    }

    pub fn is_air(&self) -> bool {
        self.name == "minecraft:air"
            || self.name == "minecraft:cave_air"
            || self.name == "minecraft:void_air"
    }

    pub fn is_transparent(&self) -> bool {
        self.is_air()
            || self.name.contains("glass")
            || self.name == "minecraft:barrier"
            || self.name == "minecraft:light"
    }

    pub fn is_water(&self) -> bool {
        self.name == "minecraft:water"
    }

    pub fn get_property(&self, key: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| *v)
    }
}
