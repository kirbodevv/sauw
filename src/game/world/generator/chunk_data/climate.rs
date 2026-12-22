use bevy::prelude::Vec3;
use noise::NoiseFn;

use crate::game::world::generator::noise::{WorldNoise, normalize};

#[derive(Default, Clone, Copy)]
pub struct CellClimate {
    pub temp: f64,
    pub humid: f64,
}

pub fn generate_surface(noise: &WorldNoise, position: Vec3, height: f64) -> CellClimate {
    let x = f64::from(position.x);
    let y = f64::from(position.y);
    let z = f64::from(position.z);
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

    let latitude_factor = f64::from(position.normalize().z.abs());
    let temp = (0.2 + 0.7 * (1.0 - latitude_factor) + (temperature_noise - 0.5) * 0.2
        - height.clamp(0.0, 1.0) * 0.35)
        .clamp(0.0, 1.0);

    CellClimate {
        temp,
        humid: humidity,
    }
}

#[cfg(test)]
mod tests {
    use super::generate_surface;
    use crate::game::world::{
        config::WorldSeed,
        generator::noise::{NoiseSettings, WorldNoise},
        sphere::{WRAPPED_NOISE_RADIUS, wrapped_tile_direction},
    };

    fn test_noise() -> WorldNoise {
        WorldNoise::new(NoiseSettings {
            height_scale: 0.01,
            temperature_scale: 0.005,
            humidity_scale: 0.001,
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
        let north = generate_surface(
            &noise,
            wrapped_tile_direction(0, 64) * WRAPPED_NOISE_RADIUS,
            0.3,
        );
        let south = generate_surface(
            &noise,
            wrapped_tile_direction(0, 192) * WRAPPED_NOISE_RADIUS,
            0.3,
        );

        assert!(equator.temp > north.temp);
        assert!(equator.temp > south.temp);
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
