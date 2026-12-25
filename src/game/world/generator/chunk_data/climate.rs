use bevy::prelude::Vec3;
use noise::NoiseFn;

use crate::game::world::generator::noise::{WorldNoise, normalize};

#[derive(Default, Clone, Copy)]
pub struct CellClimate {
    pub temp: f64,
    pub humid: f64,
}

pub fn generate_surface(noise: &WorldNoise, position: Vec3, height: f64) -> CellClimate {
    let direction = position.normalize();
    let x = f64::from(direction.x);
    let y = f64::from(direction.y);
    let z = f64::from(direction.z);
    let temperature_noise = normalize(noise.temp.get([
        x * noise.settings.temperature_scale,
        y * noise.settings.temperature_scale,
        z * noise.settings.temperature_scale,
    ]));
    let humidity = normalize(noise.humid.get([
        x * noise.settings.humidity_scale,
        y * noise.settings.humidity_scale,
        z * noise.settings.humidity_scale,
    ]));

    let latitude_factor = f64::from(direction.z.abs());
    let latitude_cooling = latitude_factor * latitude_factor;
    let regional_temp = 0.18 + 0.78 * (1.0 - latitude_cooling) + (temperature_noise - 0.5) * 0.06
        - height.clamp(0.0, 1.0) * 0.18;
    let polar_cap = smoothstep(0.88, 0.97, latitude_factor);
    let temp = (regional_temp * (1.0 - polar_cap) + 0.12 * polar_cap).clamp(0.0, 1.0);

    CellClimate {
        temp,
        humid: humidity,
    }
}

fn smoothstep(edge0: f64, edge1: f64, value: f64) -> f64 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::generate_surface;
    use crate::game::world::{
        config::WorldSeed,
        generator::noise::{NoiseSettings, WorldNoise},
        sphere::{WRAPPED_MAP_TILES, WRAPPED_NOISE_RADIUS, wrapped_tile_direction},
    };

    fn test_noise() -> WorldNoise {
        WorldNoise::new(NoiseSettings {
            height_scale: 8.0,
            temperature_scale: 3.25,
            humidity_scale: 0.65,
            continent_frequency: 2.4,
            continent_strength: 0.8,
            sea_level: 0.52,
            seed: WorldSeed(73),
        })
    }

    #[test]
    fn spherical_temperature_is_colder_at_both_poles_than_equator() {
        let noise = test_noise();
        let equator = generate_surface(
            &noise,
            wrapped_tile_direction(0, 0) * WRAPPED_NOISE_RADIUS,
            0.3,
        );
        let map_size = i64::from(WRAPPED_MAP_TILES);
        let north_pole = map_size / 4;
        let south_pole = map_size * 3 / 4;
        let north = generate_surface(
            &noise,
            wrapped_tile_direction(0, north_pole) * WRAPPED_NOISE_RADIUS,
            0.3,
        );
        let south = generate_surface(
            &noise,
            wrapped_tile_direction(0, south_pole) * WRAPPED_NOISE_RADIUS,
            0.3,
        );

        assert!(equator.temp > north.temp);
        assert!(equator.temp > south.temp);
        assert!(equator.temp > 0.28);
        assert!(north.temp < 0.28);
        assert!(south.temp < 0.28);

        let subtropical = generate_surface(
            &noise,
            wrapped_tile_direction(0, map_size / 16) * WRAPPED_NOISE_RADIUS,
            0.3,
        );
        let temperate = generate_surface(
            &noise,
            wrapped_tile_direction(0, map_size / 8) * WRAPPED_NOISE_RADIUS,
            0.3,
        );
        assert!(subtropical.temp > temperate.temp);

        let test_scale = map_size / 256;
        for y in [
            48, 50, 52, 54, 56, 58, 62, 194, 196, 198, 200, 202, 204, 206, 208,
        ] {
            for x in (0..map_size).step_by((map_size / 16) as usize) {
                let polar = generate_surface(
                    &noise,
                    wrapped_tile_direction(x, y * test_scale) * WRAPPED_NOISE_RADIUS,
                    0.5,
                );
                assert!(polar.temp < 0.30, "warm polar climate at ({x}, {y})");
            }
        }
    }

    #[test]
    fn spherical_temperature_uses_elevation_and_is_seed_deterministic() {
        let noise = test_noise();
        let point = wrapped_tile_direction(24, 31) * WRAPPED_NOISE_RADIUS;
        let low = generate_surface(&noise, point, 0.1);
        let high = generate_surface(&noise, point, 0.9);
        let repeated = generate_surface(&test_noise(), point, 0.1);

        assert!(low.temp > high.temp);
        assert_eq!(low.temp, repeated.temp);
        assert_eq!(low.humid, repeated.humid);
    }
}
