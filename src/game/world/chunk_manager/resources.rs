use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

use crate::{
    constants::{CHUNK_SIZE, GROUND_LAYER, OBJECT_LAYER},
    game::{
        registry::block_registry::BlockId,
        world::{
            ChunkCoord, SurfaceChunkCoord,
            sphere::canonical_surface_tile,
            types::{ChunkBlocks, idx_2d},
        },
    },
};

#[derive(Resource, Default)]
pub struct ChunkManager {
    entities: HashMap<ChunkCoord, Entity>,
}

impl ChunkManager {
    pub fn spawned_chunks(&self) -> Vec<ChunkCoord> {
        self.entities.keys().copied().collect()
    }

    pub fn is_spawned(&self, coord: &ChunkCoord) -> bool {
        self.entities.contains_key(coord)
    }

    pub fn entity(&self, coord: &ChunkCoord) -> Option<Entity> {
        self.entities.get(coord).copied()
    }

    pub fn register(&mut self, coord: ChunkCoord, entity: Entity) {
        self.entities.insert(coord, entity);
    }

    pub fn unregister(&mut self, coord: &ChunkCoord) -> Option<Entity> {
        self.entities.remove(coord)
    }
}

#[derive(Resource, Default)]
pub struct ChunkBlocksStore {
    blocks: HashMap<SurfaceChunkCoord, ChunkBlocks>,
}

#[derive(Resource, Default)]
pub struct DirtyChunks {
    pub ground: HashSet<ChunkCoord>,
    pub objects: HashSet<ChunkCoord>,
}

impl ChunkBlocksStore {
    pub fn chart_source(&self, chart_coord: ChunkCoord) -> Option<(&ChunkBlocks, bool)> {
        let (surface_coord, mirror_y) = SurfaceChunkCoord::from_chart_chunk(chart_coord);
        self.blocks
            .get(&surface_coord)
            .map(|blocks| (blocks, mirror_y))
    }

    pub fn insert(&mut self, coord: SurfaceChunkCoord, blocks: ChunkBlocks) {
        self.blocks.insert(coord, blocks);
    }

    pub fn set_block(
        &mut self,
        tile_x: i32,
        tile_y: i32,
        layer: u8,
        id: BlockId,
    ) -> Vec<ChunkCoord> {
        if layer as usize != GROUND_LAYER && layer as usize != OBJECT_LAYER {
            return Vec::new();
        }

        let (tile_x, tile_y) = canonical_surface_tile(tile_x, tile_y);
        let source_coord = SurfaceChunkCoord {
            x: tile_x / CHUNK_SIZE as i32,
            y: tile_y / CHUNK_SIZE as i32,
        };
        let Some(blocks) = self.blocks.get_mut(&source_coord) else {
            return Vec::new();
        };

        let local_x = tile_x.rem_euclid(CHUNK_SIZE as i32) as usize;
        let local_y = tile_y.rem_euclid(CHUNK_SIZE as i32) as usize;
        let index = idx_2d(local_x, local_y);
        match layer as usize {
            GROUND_LAYER => blocks.ground[index] = id,
            OBJECT_LAYER => blocks.objects[index] = id,
            _ => unreachable!(),
        }

        let alias_tiles = crate::game::world::sphere::equivalent_surface_tiles(tile_x, tile_y);
        alias_tiles
            .map(|(x, y)| ChunkCoord::from_world_block_pos(x, y))
            .to_vec()
    }
}

#[derive(Resource, Default)]
pub struct RequiredChunks {
    pub set: HashSet<ChunkCoord>,
    pub ordered: Vec<ChunkCoord>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChunkLoadState {
    Generating,
    AwaitingSpawn,
}

#[derive(Default, Resource)]
pub struct PendingChunkSpawns {
    pub state: HashMap<ChunkCoord, ChunkLoadState>,
    pub generating: HashSet<SurfaceChunkCoord>,
}

#[cfg(test)]
mod tests {
    use super::ChunkBlocksStore;
    use crate::game::{
        registry::block_registry::BlockId,
        world::{
            ChunkCoord, SurfaceChunkCoord,
            sphere::WRAPPED_MAP_CHUNKS,
            types::{ChunkBlocks, idx_2d},
        },
    };

    #[test]
    fn block_edits_are_stored_once_and_visible_in_both_chart_views() {
        let canonical_chart = ChunkCoord { x: 0, y: 0 };
        let alias_chart = ChunkCoord {
            x: WRAPPED_MAP_CHUNKS / 2,
            y: WRAPPED_MAP_CHUNKS / 2 - 1,
        };
        let surface_chunk = SurfaceChunkCoord { x: 0, y: 0 };
        let mut store = ChunkBlocksStore::default();
        store.insert(surface_chunk, ChunkBlocks::default());

        let changed = store.set_block(0, 0, 1, BlockId(42));
        assert_eq!(changed, vec![canonical_chart, alias_chart]);
        assert_eq!(store.blocks.len(), 1);
        let (canonical_blocks, canonical_mirror) = store.chart_source(canonical_chart).unwrap();
        let (alias_blocks, alias_mirror) = store.chart_source(alias_chart).unwrap();
        assert!(!canonical_mirror);
        assert!(alias_mirror);
        assert!(std::ptr::eq(canonical_blocks, alias_blocks));
        assert_eq!(canonical_blocks.objects[idx_2d(0, 0)], BlockId(42));
    }
}
