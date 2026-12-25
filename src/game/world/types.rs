use bevy::prelude::*;

use crate::{
    constants::{CHUNK_LAYER_VOLUME, CHUNK_SIZE, CHUNK_WORLD, TILE_SIZE},
    game::world::sphere::{WRAPPED_MAP_CHUNKS, canonical_surface_tile},
};

use crate::game::registry::block_registry::BlockId;

const _: () = assert!(WRAPPED_MAP_CHUNKS % 4 == 0);

#[inline]
pub fn idx_2d(x: usize, y: usize) -> usize {
    x + y * CHUNK_SIZE
}

#[derive(Clone, Copy)]
pub struct ChunkBlocks {
    pub ground: [BlockId; CHUNK_LAYER_VOLUME],
    pub objects: [BlockId; CHUNK_LAYER_VOLUME],
    pub elevation: [f32; CHUNK_LAYER_VOLUME],
}

impl Default for ChunkBlocks {
    fn default() -> Self {
        Self {
            ground: [BlockId::AIR; CHUNK_LAYER_VOLUME],
            objects: [BlockId::AIR; CHUNK_LAYER_VOLUME],
            elevation: [0.0; CHUNK_LAYER_VOLUME],
        }
    }
}

#[inline]
pub fn chunk_positions() -> impl Iterator<Item = (usize, usize)> {
    (0..CHUNK_SIZE).flat_map(|x| (0..CHUNK_SIZE).map(move |y| (x, y)))
}

#[derive(Component)]
pub struct Chunk;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub x: i32,
    pub y: i32,
}

impl ChunkCoord {
    pub fn from_world_block_pos(x: i32, y: i32) -> Self {
        Self::from_world_pos(x as f32 * TILE_SIZE, y as f32 * TILE_SIZE)
    }

    pub fn from_world_pos(x: f32, y: f32) -> Self {
        Self {
            x: ((x / CHUNK_WORLD).floor() as i32).rem_euclid(WRAPPED_MAP_CHUNKS),
            y: ((y / CHUNK_WORLD).floor() as i32).rem_euclid(WRAPPED_MAP_CHUNKS),
        }
    }

    pub fn to_world_pos(self) -> Vec2 {
        Vec2::new(self.x as f32, self.y as f32) * CHUNK_WORLD
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SurfaceChunkCoord {
    pub x: i32,
    pub y: i32,
}

impl SurfaceChunkCoord {
    /// Resolves a rendered chart chunk to its unique surface chunk and reports
    /// whether its rows must be read in reverse order.
    pub fn from_chart_chunk(chart: ChunkCoord) -> (Self, bool) {
        let chart_x = chart.x.rem_euclid(WRAPPED_MAP_CHUNKS);
        let chart_y = chart.y.rem_euclid(WRAPPED_MAP_CHUNKS);
        let quarter = WRAPPED_MAP_CHUNKS / 4;
        let half = WRAPPED_MAP_CHUNKS / 2;
        let three_quarters = quarter * 3;

        if (quarter..half).contains(&chart_y) {
            (
                Self {
                    x: (chart_x + half).rem_euclid(WRAPPED_MAP_CHUNKS),
                    y: half - 1 - chart_y,
                },
                true,
            )
        } else if (half..three_quarters).contains(&chart_y) {
            (
                Self {
                    x: (chart_x + half).rem_euclid(WRAPPED_MAP_CHUNKS),
                    y: 3 * half - 1 - chart_y,
                },
                true,
            )
        } else {
            (
                Self {
                    x: chart_x,
                    y: chart_y,
                },
                false,
            )
        }
    }

    pub fn from_chart_tile(tile_x: i32, tile_y: i32) -> Self {
        let (x, y) = canonical_surface_tile(tile_x, tile_y);
        Self {
            x: x / CHUNK_SIZE as i32,
            y: y / CHUNK_SIZE as i32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ChunkCoord, SurfaceChunkCoord};
    use crate::{constants::CHUNK_SIZE, game::world::sphere::WRAPPED_MAP_CHUNKS};

    #[test]
    fn chart_alias_chunks_share_one_surface_chunk() {
        let canonical = SurfaceChunkCoord { x: 0, y: 0 };
        let half = WRAPPED_MAP_CHUNKS / 2;
        assert_eq!(
            SurfaceChunkCoord::from_chart_chunk(ChunkCoord { x: 0, y: 0 }),
            (canonical, false)
        );
        assert_eq!(
            SurfaceChunkCoord::from_chart_chunk(ChunkCoord {
                x: half,
                y: half - 1,
            }),
            (canonical, true)
        );

        let south_pole_alias = SurfaceChunkCoord {
            x: 0,
            y: WRAPPED_MAP_CHUNKS - 1,
        };
        assert_eq!(
            SurfaceChunkCoord::from_chart_chunk(ChunkCoord { x: half, y: half }),
            (south_pole_alias, true)
        );
    }

    #[test]
    fn block_coordinates_wrap_to_canonical_chunks_for_negative_positions() {
        assert_eq!(ChunkCoord::from_world_block_pos(CHUNK_SIZE as i32, 0).x, 1);
        assert_eq!(
            ChunkCoord::from_world_block_pos(-1, 0).x,
            WRAPPED_MAP_CHUNKS - 1
        );
        assert_eq!(
            ChunkCoord::from_world_block_pos(-(CHUNK_SIZE as i32), -(CHUNK_SIZE as i32)),
            ChunkCoord {
                x: WRAPPED_MAP_CHUNKS - 1,
                y: WRAPPED_MAP_CHUNKS - 1
            }
        );
        let map_period_blocks = WRAPPED_MAP_CHUNKS * CHUNK_SIZE as i32;
        assert_eq!(
            ChunkCoord::from_world_block_pos(map_period_blocks, map_period_blocks),
            ChunkCoord::from_world_block_pos(0, 0)
        );
    }
}
