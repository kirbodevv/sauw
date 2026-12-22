use super::{ChunkBlocksStore, ChunkLoadState, ChunkManager, PendingChunkSpawns, RequiredChunks};
use crate::game::world::{
    Chunk, ChunkCoord, SurfaceChunkCoord,
    config::WorldConfig,
    generator::ChunkGenerateRequest,
    render::chunk_spawner::{DespawnChunk, SpawnChunk},
};
use bevy::prelude::*;

pub(super) fn spawn_required_chunks(
    mut g_writer: MessageWriter<ChunkGenerateRequest>,
    mut s_writer: MessageWriter<SpawnChunk>,
    mut pending: ResMut<PendingChunkSpawns>,
    manager: Res<ChunkManager>,
    store: Res<ChunkBlocksStore>,
    required: Res<RequiredChunks>,
    config: Res<WorldConfig>,
) {
    pending.state.retain(|coord, state| {
        if manager.is_spawned(coord) {
            return false;
        }

        if *state == ChunkLoadState::Generating && store.chart_source(*coord).is_some() {
            s_writer.write(SpawnChunk {
                chunk_coord: *coord,
            });
            *state = ChunkLoadState::AwaitingSpawn;
        }

        true
    });

    let mut budget = config.max_chunk_ops_per_frame;

    for coord in required.ordered.iter() {
        if budget == 0 {
            break;
        }

        if manager.is_spawned(coord) || pending.state.contains_key(coord) {
            continue;
        }

        if store.chart_source(*coord).is_some() {
            s_writer.write(SpawnChunk {
                chunk_coord: *coord,
            });
            pending.state.insert(*coord, ChunkLoadState::AwaitingSpawn);
        } else {
            let (surface_coord, _) = SurfaceChunkCoord::from_chart_chunk(*coord);
            if pending.generating.insert(surface_coord) {
                g_writer.write(ChunkGenerateRequest(surface_coord));
            }
            pending.state.insert(*coord, ChunkLoadState::Generating);
        }

        budget -= 1;
    }
}

pub(super) fn despawn_unrequired_chunks(
    mut d_writer: MessageWriter<DespawnChunk>,
    required: Res<RequiredChunks>,
    chunks: Query<(Entity, &ChunkCoord), With<Chunk>>,
) {
    for (_, chunk) in &chunks {
        if !required.set.contains(chunk) {
            d_writer.write(DespawnChunk {
                chunk_coord: *chunk,
            });
        }
    }
}
