use bevy::prelude::*;

use crate::game::world::sphere::wrapped_surface_direction;

/// Global planetary position as a unit direction vector in planet space.
/// The player's Transform remains an unbounded local map-chart position used by
/// movement, camera tracking, and rendering.
#[derive(Component)]
pub struct PlanetaryPosition {
    pub direction: Vec3,
}

impl PlanetaryPosition {
    pub fn new(local_chart_position: Vec2) -> Self {
        Self {
            direction: wrapped_surface_direction(local_chart_position)
                .expect("player's local map position must be finite"),
        }
    }

    pub fn update_from_local_chart(&mut self, local_chart_position: Vec2) {
        if let Some(direction) = wrapped_surface_direction(local_chart_position) {
            self.direction = direction;
        }
    }
}
