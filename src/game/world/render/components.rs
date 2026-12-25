use bevy::prelude::*;

use crate::{constants::CHUNK_SIZE, game::world::ChunkCoord};

#[derive(Component)]
pub struct BlockEntity;

#[derive(Component)]
pub struct ChunkMesh {
    pub coord: ChunkCoord,
}
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockPos {
    pub x: u8,
    pub y: u8,
    pub layer: u8,
}

impl BlockPos {
    pub fn new(x: u8, y: u8, layer: u8) -> Self {
        Self { x, y, layer }
    }

    pub fn from_world_block_pos(x: i32, y: i32, layer: u8) -> Self {
        Self::new(
            x.rem_euclid(CHUNK_SIZE as i32) as u8,
            y.rem_euclid(CHUNK_SIZE as i32) as u8,
            layer,
        )
    }
}
