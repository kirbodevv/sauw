use crate::{
    constants::{CHUNK_LAYER_VOLUME, CHUNK_SIZE},
    game::{
        registry::biome_registry::BiomeId,
        world::{
            SurfaceChunkCoord, chunk_positions,
            generator::{
                chunk_data::climate::CellClimate,
                mappers::{BiomeMapper, LayerMapper},
                noise::WorldNoise,
            },
            sphere::{WRAPPED_NOISE_RADIUS, wrapped_tile_direction},
            types::idx_2d,
        },
    },
};

pub mod biome;
pub mod climate;
pub mod height;
pub mod layer;

pub struct ChunkData {
    pub climate_map: [CellClimate; CHUNK_LAYER_VOLUME],
    pub height_map: [f64; CHUNK_LAYER_VOLUME],
    pub biome_map: [BiomeId; CHUNK_LAYER_VOLUME],
}

pub fn generate(
    coord: SurfaceChunkCoord,
    noise: &WorldNoise,
    biome_mapper: &BiomeMapper,
    layer_mapper: &LayerMapper,
) -> ChunkData {
    let mut climate_map = [CellClimate::default(); CHUNK_LAYER_VOLUME];
    let mut height_map = [0.0; CHUNK_LAYER_VOLUME];
    let mut biome_map = [BiomeId(0); CHUNK_LAYER_VOLUME];

    for (x, y) in chunk_positions() {
        let tile_x = i64::from(coord.x) * CHUNK_SIZE as i64 + x as i64;
        let tile_y = i64::from(coord.y) * CHUNK_SIZE as i64 + y as i64;
        let position = wrapped_tile_direction(tile_x, tile_y) * WRAPPED_NOISE_RADIUS;
        let height = height::generate_surface(noise, position);
        let climate = climate::generate_surface(noise, position, height);
        let layer = layer::generate(layer_mapper, height);
        let biome = biome::generate(biome_mapper, layer, climate);

        let index = idx_2d(x, y);

        climate_map[index] = climate;
        height_map[index] = height;
        biome_map[index] = biome;
    }

    ChunkData {
        climate_map,
        height_map,
        biome_map,
    }
}
