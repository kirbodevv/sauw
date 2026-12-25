use bevy::prelude::Vec3;
use bevy_rapier2d::na::clamp;
use noise::NoiseFn;

use crate::game::world::generator::noise::{WorldNoise, normalize};

pub fn generate_surface(noise: &WorldNoise, position: Vec3) -> f64 {
    let x = f64::from(position.x);
    let y = f64::from(position.y);
    let z = f64::from(position.z);
    let terrain = normalize(noise.terrain.get([
        x * noise.settings.height_scale,
        y * noise.settings.height_scale,
        z * noise.settings.height_scale,
    ]));
    let continent = normalize(noise.continent.get([x * 0.0001, y * 0.0001, z * 0.0001]));
    let continent_bias = (continent - 0.5) * 2.0;

    clamp(terrain + continent_bias * 0.35, 0.0, 1.0).powf(1.3)
}

#[cfg(test)]
mod tests {
    use super::generate_surface;
    use crate::game::world::{
        config::WorldSeed,
        generator::noise::{NoiseSettings, WorldNoise},
        sphere::{WRAPPED_MAP_TILES, WRAPPED_NOISE_RADIUS, wrapped_tile_direction},
    };

    #[test]
    fn wrapped_terrain_is_deterministic_and_smooth_at_tile_scale() {
        let noise = WorldNoise::new(NoiseSettings {
            height_scale: 0.01,
            temperature_scale: 0.005,
            humidity_scale: 0.001,
            seed: WorldSeed(47),
        });
        let a = wrapped_tile_direction(24, 31) * WRAPPED_NOISE_RADIUS;
        let b = wrapped_tile_direction(25, 31) * WRAPPED_NOISE_RADIUS;
        let repeated =
            wrapped_tile_direction(24 + i64::from(WRAPPED_MAP_TILES), 31) * WRAPPED_NOISE_RADIUS;
        let height_a = generate_surface(&noise, a);
        let height_b = generate_surface(&noise, b);
        let height_repeated = generate_surface(&noise, repeated);

        assert!((height_a - height_repeated).abs() < f64::EPSILON);
        assert!((height_a - height_b).abs() < 0.05);
    }
}
