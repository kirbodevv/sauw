use std::collections::HashSet;

use bevy::prelude::*;

use crate::game::{
    player::{CurrentPlayerChunk, Player},
    world::{
        Chunk, ChunkCoord,
        config::WorldConfig,
        sphere::{
            WRAPPED_MAP_CHUNKS, WRAPPED_MAP_WORLD, nearest_wrapped_coordinate,
            shortest_wrapped_delta,
        },
    },
};

use super::RequiredChunks;

pub(super) fn compute_required_chunks(
    mut required_chunks: ResMut<RequiredChunks>,
    player_chunk: Res<CurrentPlayerChunk>,
    config: Res<WorldConfig>,
) {
    if !player_chunk.is_changed() {
        return;
    }

    let Some(player_chunk) = player_chunk.0 else {
        return;
    };

    let load_radius = config.load_radius;

    let mut required = HashSet::new();
    for cx in (player_chunk.x - load_radius)..=(player_chunk.x + load_radius) {
        for cy in (player_chunk.y - load_radius)..=(player_chunk.y + load_radius) {
            required.insert(ChunkCoord {
                x: cx.rem_euclid(WRAPPED_MAP_CHUNKS),
                y: cy.rem_euclid(WRAPPED_MAP_CHUNKS),
            });
        }
    }

    let mut ordered: Vec<ChunkCoord> = required.iter().copied().collect();
    ordered.sort_by_key(|coord| {
        let period = WRAPPED_MAP_CHUNKS as f32;
        let dx = shortest_wrapped_delta((coord.x - player_chunk.x) as f32, period) as i64;
        let dy = shortest_wrapped_delta((coord.y - player_chunk.y) as f32, period) as i64;
        dx * dx + dy * dy
    });

    required_chunks.set = required;
    required_chunks.ordered = ordered;
}

#[allow(clippy::type_complexity)]
pub(super) fn reposition_wrapped_chunks(
    player: Single<&Transform, With<Player>>,
    mut chunks: Query<(&ChunkCoord, &mut Transform), (With<Chunk>, Without<Player>)>,
) {
    let player_position = player.translation;
    for (coord, mut transform) in &mut chunks {
        let canonical = coord.to_world_pos();
        let nearest_x =
            nearest_wrapped_coordinate(canonical.x, player_position.x, WRAPPED_MAP_WORLD);
        let nearest_y =
            nearest_wrapped_coordinate(canonical.y, player_position.y, WRAPPED_MAP_WORLD);
        transform.translation.x = nearest_x;
        transform.translation.y = nearest_y;
    }
}
