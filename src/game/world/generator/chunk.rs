use rand::{Rng, SeedableRng, rngs::SmallRng};

use crate::{
    constants::{CHUNK_LAYER_VOLUME, CHUNK_SIZE},
    game::{
        registry::{biome_registry::BiomeId, block_registry::BlockId},
        world::{
            SurfaceChunkCoord, chunk_positions,
            generator::{chunk_data, context::GenerationContext},
            sphere::canonical_surface_tile,
            types::{ChunkBlocks, idx_2d},
        },
    },
};

pub fn generate_chunk(coord: SurfaceChunkCoord, ctx: &GenerationContext) -> ChunkBlocks {
    let data = chunk_data::generate(coord, &ctx.noise, &ctx.biome_mapper, &ctx.layer_mapper);
    generate_blocks(
        &data.biome_map,
        &data.height_map,
        ctx.noise.settings.seed.0,
        coord,
        ctx,
    )
}

fn generate_blocks(
    biome_map: &[BiomeId; CHUNK_LAYER_VOLUME],
    height_map: &[f64; CHUNK_LAYER_VOLUME],
    world_seed: u32,
    coord: SurfaceChunkCoord,
    ctx: &GenerationContext,
) -> ChunkBlocks {
    let mut blocks = ChunkBlocks::default();

    for (x, y) in chunk_positions() {
        let index = idx_2d(x, y);
        let tile_x = coord.x * CHUNK_SIZE as i32 + x as i32;
        let tile_y = coord.y * CHUNK_SIZE as i32 + y as i32;
        let mut objects_rng = SmallRng::seed_from_u64(object_seed(world_seed, tile_x, tile_y));
        let biome = ctx.biomes.by_id(biome_map[index]);
        let mut top = BlockId::AIR;

        if let Some(objects) = &biome.objects {
            let r: f32 = objects_rng.random();
            let mut cumulative = 0.0;
            for object in objects {
                cumulative += object.chance;
                if r < cumulative {
                    top = object.block;
                    break;
                }
            }
        }

        blocks.ground[index] = biome.surface;
        blocks.objects[index] = top;
        blocks.elevation[index] = height_map[index] as f32;
    }

    blocks
}

fn object_seed(world_seed: u32, tile_x: i32, tile_y: i32) -> u64 {
    let (canonical_x, canonical_y) = canonical_surface_tile(tile_x, tile_y);
    let x = u64::from(canonical_x as u32);
    let y = u64::from(canonical_y as u32);
    let combined = u64::from(world_seed).rotate_left(32)
        ^ x.wrapping_mul(0x9E37_79B1_85EB_CA87)
        ^ y.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);

    mix_seed(combined)
}

fn mix_seed(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

#[cfg(test)]
mod tests {
    use super::object_seed;
    use crate::game::world::sphere::{WRAPPED_MAP_TILES, equivalent_surface_tiles};

    #[test]
    fn object_seed_is_stable_for_same_world_and_tile() {
        assert_eq!(object_seed(123, 12, 3), object_seed(123, 12, 3));
    }

    #[test]
    fn object_seed_distinguishes_coordinates_with_equal_sum() {
        assert_ne!(object_seed(0, 1, 0), object_seed(0, 0, 1));
    }

    #[test]
    fn object_seed_accounts_for_world_seed_and_canonical_coordinates() {
        assert_ne!(object_seed(1, 5, 7), object_seed(2, 5, 7));
        assert_ne!(object_seed(1, 5, 7), object_seed(1, 7, 5));
    }

    #[test]
    fn object_seed_matches_for_equivalent_pole_chart_tiles() {
        for (x, y) in [(0, 0), (5, WRAPPED_MAP_TILES - 6)] {
            let [canonical, alias] = equivalent_surface_tiles(x, y);
            assert_eq!(
                object_seed(1, canonical.0, canonical.1),
                object_seed(1, alias.0, alias.1)
            );
        }
    }
}
