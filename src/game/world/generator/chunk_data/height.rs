use bevy::prelude::Vec3;
use bevy_rapier2d::na::clamp;
use noise::NoiseFn;

use crate::game::world::generator::noise::{WorldNoise, normalize};

pub fn generate_surface(noise: &WorldNoise, position: Vec3) -> f64 {
    let direction = position.normalize();
    let x = f64::from(direction.x);
    let y = f64::from(direction.y);
    let z = f64::from(direction.z);
    let terrain_frequency = noise.settings.height_scale;
    let terrain = normalize(noise.terrain.get([
        x * terrain_frequency,
        y * terrain_frequency,
        z * terrain_frequency,
    ]));
    let continent_frequency = noise.settings.continent_frequency;
    let continent = normalize(noise.continent.get([
        x * continent_frequency,
        y * continent_frequency,
        z * continent_frequency,
    ]));
    let continental_elevation = (continent - 0.5) * noise.settings.continent_strength;
    let terrain_detail = (terrain - 0.5) * 0.25;

    clamp(
        noise.settings.sea_level + continental_elevation + terrain_detail,
        0.0,
        1.0,
    )
    .powf(1.3)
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
    fn continent_distribution_is_not_collapsed_to_one_land_or_ocean_mass() {
        let sample_step = i64::from(WRAPPED_MAP_TILES / 64);

        for seed in [0, 1, 47, 73, 1337] {
            let noise = WorldNoise::new(NoiseSettings {
                height_scale: 8.0,
                temperature_scale: 3.25,
                humidity_scale: 0.65,
                continent_frequency: 2.4,
                continent_strength: 0.8,
                sea_level: 0.52,
                seed: WorldSeed(seed),
            });
            let mut land_samples = 0;
            let mut ocean_samples = 0;
            let mut total_samples = 0;
            let mut matching_neighbors = 0;
            let mut total_neighbors = 0;

            for y in (0..i64::from(WRAPPED_MAP_TILES)).step_by(sample_step as usize) {
                let mut land_row = Vec::with_capacity(64);
                for x in (0..i64::from(WRAPPED_MAP_TILES)).step_by(sample_step as usize) {
                    let position = wrapped_tile_direction(x, y) * WRAPPED_NOISE_RADIUS;
                    let height = generate_surface(&noise, position);
                    let is_land = height >= 0.45;
                    land_samples += usize::from(is_land);
                    ocean_samples += usize::from(height < 0.35);
                    total_samples += 1;
                    land_row.push(is_land);
                }
                for index in 0..land_row.len() {
                    matching_neighbors +=
                        usize::from(land_row[index] == land_row[(index + 1) % land_row.len()]);
                    total_neighbors += 1;
                }
            }

            let land_fraction = land_samples as f64 / total_samples as f64;
            let ocean_fraction = ocean_samples as f64 / total_samples as f64;
            let neighbor_agreement = matching_neighbors as f64 / total_neighbors as f64;
            assert!(
                (0.2..0.8).contains(&land_fraction),
                "unexpected land fraction for seed {seed}: {land_fraction}"
            );
            assert!(
                ocean_fraction > 0.10,
                "oceans are too small for seed {seed}: {ocean_fraction}"
            );
            assert!(
                neighbor_agreement > 0.65,
                "continents are too fragmented for seed {seed}: {neighbor_agreement}"
            );
        }
    }

    #[test]
    fn terrain_is_independent_of_world_radius() {
        let noise = WorldNoise::new(NoiseSettings {
            height_scale: 8.0,
            temperature_scale: 3.25,
            humidity_scale: 0.65,
            continent_frequency: 2.4,
            continent_strength: 0.8,
            sea_level: 0.52,
            seed: WorldSeed(47),
        });
        let direction = wrapped_tile_direction(24, 31);
        let small_world = generate_surface(&noise, direction * 16.0);
        let large_world = generate_surface(&noise, direction * 4096.0);

        assert!((small_world - large_world).abs() < f64::EPSILON);
    }

    #[test]
    fn wrapped_terrain_is_deterministic_across_map_and_pole_seams() {
        let noise = WorldNoise::new(NoiseSettings {
            height_scale: 8.0,
            temperature_scale: 3.25,
            humidity_scale: 0.65,
            continent_frequency: 2.4,
            continent_strength: 0.8,
            sea_level: 0.52,
            seed: WorldSeed(47),
        });
        let a = wrapped_tile_direction(24, 31) * WRAPPED_NOISE_RADIUS;

        let repeated =
            wrapped_tile_direction(24 + i64::from(WRAPPED_MAP_TILES), 31) * WRAPPED_NOISE_RADIUS;
        let height_a = generate_surface(&noise, a);

        let height_repeated = generate_surface(&noise, repeated);
        let quarter = i64::from(WRAPPED_MAP_TILES / 4);
        let half = i64::from(WRAPPED_MAP_TILES / 2);
        let before_north_pole = wrapped_tile_direction(12, quarter - 1) * WRAPPED_NOISE_RADIUS;
        let after_north_pole = wrapped_tile_direction(12 + half, quarter) * WRAPPED_NOISE_RADIUS;
        let height_before_pole = generate_surface(&noise, before_north_pole);
        let height_after_pole = generate_surface(&noise, after_north_pole);

        assert!((height_a - height_repeated).abs() < f64::EPSILON);
        assert!((height_before_pole - height_after_pole).abs() < f64::EPSILON);
    }
}
