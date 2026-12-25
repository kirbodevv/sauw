use bevy::prelude::{Vec2, Vec3};

use crate::constants::{CHUNK_SIZE, TILE_SIZE};

pub const WRAPPED_MAP_TILES: i32 = CHUNK_SIZE as i32 * 64;
pub const WRAPPED_MAP_CHUNKS: i32 = WRAPPED_MAP_TILES / CHUNK_SIZE as i32;
pub const WRAPPED_MAP_WORLD: f32 = WRAPPED_MAP_TILES as f32 * TILE_SIZE;

/// Keeps noise settings in tile-space rather than using the visual map radius.
pub const WRAPPED_NOISE_RADIUS: f32 = WRAPPED_MAP_TILES as f32 / core::f32::consts::TAU;

pub fn wrap_map_position(position: Vec2) -> Vec2 {
    position.rem_euclid(Vec2::splat(WRAPPED_MAP_WORLD))
}

pub fn shortest_wrapped_delta(delta: f32, period: f32) -> f32 {
    (delta + period * 0.5).rem_euclid(period) - period * 0.5
}

pub fn nearest_wrapped_coordinate(canonical: f32, reference: f32, period: f32) -> f32 {
    canonical + ((reference - canonical) / period).round() * period
}

/// Returns a stable tile address for a point on the sphere, independent of
/// which side of a pole the flat map chart uses to represent it.
pub fn canonical_surface_tile(tile_x: i32, tile_y: i32) -> (i32, i32) {
    let x = tile_x.rem_euclid(WRAPPED_MAP_TILES);
    let y = tile_y.rem_euclid(WRAPPED_MAP_TILES);
    let half_width = WRAPPED_MAP_TILES / 2;

    let quarter_height = WRAPPED_MAP_TILES / 4;
    let half_height = WRAPPED_MAP_TILES / 2;
    let three_quarter_height = quarter_height * 3;

    if (quarter_height..half_height).contains(&y) {
        (
            (x + half_width).rem_euclid(WRAPPED_MAP_TILES),
            half_height - 1 - y,
        )
    } else if (half_height..three_quarter_height).contains(&y) {
        (
            (x + half_width).rem_euclid(WRAPPED_MAP_TILES),
            3 * half_height - 1 - y,
        )
    } else {
        (x, y)
    }
}

/// Returns both chart cells that represent the same spherical surface tile.
pub fn equivalent_surface_tiles(tile_x: i32, tile_y: i32) -> [(i32, i32); 2] {
    let canonical = canonical_surface_tile(tile_x, tile_y);
    let (x, y) = canonical;
    let half_width = WRAPPED_MAP_TILES / 2;
    let alias_y = if y < WRAPPED_MAP_TILES / 4 {
        WRAPPED_MAP_TILES / 2 - 1 - y
    } else {
        3 * WRAPPED_MAP_TILES / 2 - 1 - y
    };
    let alias = ((x + half_width).rem_euclid(WRAPPED_MAP_TILES), alias_y);
    [canonical, alias]
}

/// Converts a flat tile center into its unit-sphere sample for generation.
pub fn wrapped_tile_direction(tile_x: i64, tile_y: i64) -> Vec3 {
    let period = i64::from(WRAPPED_MAP_TILES);
    let (tile_x, tile_y) = canonical_surface_tile(
        tile_x.rem_euclid(period) as i32,
        tile_y.rem_euclid(period) as i32,
    );
    map_coordinates_to_direction(
        f64::from(tile_x) + 0.5,
        f64::from(tile_y) + 0.5,
        f64::from(WRAPPED_MAP_TILES),
    )
}

fn map_coordinates_to_direction(x: f64, y: f64, period: f64) -> Vec3 {
    let longitude_phase = core::f64::consts::TAU * x / period;
    let latitude_phase = core::f64::consts::TAU * y / period;
    direction_from_phases(longitude_phase, latitude_phase)
}

fn direction_from_phases(longitude: f64, latitude_phase: f64) -> Vec3 {
    let latitude = latitude_phase.sin().asin();
    let pole_band =
        ((latitude_phase + core::f64::consts::FRAC_PI_2) / core::f64::consts::PI).floor();
    let longitude = longitude + pole_band * core::f64::consts::PI;

    Vec3::new(
        (latitude.cos() * longitude.cos()) as f32,
        (latitude.cos() * longitude.sin()) as f32,
        latitude.sin() as f32,
    )
}

pub fn wrapped_surface_direction(position: Vec2) -> Option<Vec3> {
    if !position.is_finite() {
        return None;
    }

    let wrapped = wrap_map_position(position);
    Some(map_coordinates_to_direction(
        f64::from(wrapped.x),
        f64::from(wrapped.y),
        f64::from(WRAPPED_MAP_WORLD),
    ))
}

pub fn wrapped_surface_latitude_longitude(position: Vec2) -> Option<Vec2> {
    let direction = wrapped_surface_direction(position)?;
    Some(Vec2::new(
        direction.y.atan2(direction.x),
        direction.z.clamp(-1.0, 1.0).asin(),
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        WRAPPED_MAP_CHUNKS, WRAPPED_MAP_TILES, WRAPPED_MAP_WORLD, canonical_surface_tile,
        equivalent_surface_tiles, nearest_wrapped_coordinate, shortest_wrapped_delta,
        wrap_map_position, wrapped_surface_direction, wrapped_surface_latitude_longitude,
        wrapped_tile_direction,
    };
    use bevy::prelude::Vec2;

    #[test]
    fn map_coordinates_wrap_and_repeat_surface_positions() {
        assert_eq!(
            wrap_map_position(Vec2::new(-1.0, WRAPPED_MAP_WORLD + 2.0)),
            Vec2::new(WRAPPED_MAP_WORLD - 1.0, 2.0)
        );
        assert_eq!(
            wrap_map_position(Vec2::new(WRAPPED_MAP_WORLD, -WRAPPED_MAP_WORLD)),
            Vec2::ZERO
        );

        let start = wrapped_surface_latitude_longitude(Vec2::new(123.0, 456.0)).unwrap();
        let repeated = wrapped_surface_latitude_longitude(Vec2::new(
            123.0 + WRAPPED_MAP_WORLD * 3.0,
            456.0 - WRAPPED_MAP_WORLD * 2.0,
        ))
        .unwrap();
        assert!(start.distance(repeated) < 1.0e-6);
    }

    #[test]
    fn wrapped_coordinates_use_the_nearest_periodic_image() {
        assert_eq!(
            shortest_wrapped_delta(WRAPPED_MAP_CHUNKS as f32 - 1.0, WRAPPED_MAP_CHUNKS as f32),
            -1.0
        );
        assert_eq!(
            shortest_wrapped_delta(1.0 - WRAPPED_MAP_CHUNKS as f32, WRAPPED_MAP_CHUNKS as f32),
            1.0
        );
        assert_eq!(
            nearest_wrapped_coordinate(0.0, WRAPPED_MAP_WORLD + 3.0, WRAPPED_MAP_WORLD),
            WRAPPED_MAP_WORLD
        );
        assert_eq!(
            nearest_wrapped_coordinate(WRAPPED_MAP_WORLD - 2.0, 1.0, WRAPPED_MAP_WORLD),
            -2.0
        );
    }

    #[test]
    fn pole_aliases_resolve_to_one_canonical_tile_and_same_surface_direction() {
        for (x, y) in [(0, 0), (17, 42), (9, 192), (255, 250)] {
            let [canonical, alias] = equivalent_surface_tiles(x, y);
            assert_eq!(canonical_surface_tile(alias.0, alias.1), canonical);
            assert!(
                wrapped_tile_direction(i64::from(canonical.0), i64::from(canonical.1)).distance(
                    wrapped_tile_direction(i64::from(alias.0), i64::from(alias.1))
                ) < 1.0e-5
            );
        }
    }

    #[test]
    fn global_direction_changes_continuously_as_local_position_crosses_a_pole() {
        let pole_y = WRAPPED_MAP_WORLD * 0.25;
        let before = wrapped_surface_direction(Vec2::new(0.0, pole_y - 1.0)).unwrap();
        let after = wrapped_surface_direction(Vec2::new(0.0, pole_y + 1.0)).unwrap();

        assert!(before.distance(after) < 0.002);
    }

    #[test]
    fn flat_chart_coordinates_map_to_both_poles() {
        let north =
            wrapped_surface_latitude_longitude(Vec2::new(0.0, WRAPPED_MAP_WORLD * 0.25)).unwrap();
        let south =
            wrapped_surface_latitude_longitude(Vec2::new(0.0, WRAPPED_MAP_WORLD * 0.75)).unwrap();

        assert!((north.y - core::f32::consts::FRAC_PI_2).abs() < 1.0e-6);
        assert!((south.y + core::f32::consts::FRAC_PI_2).abs() < 1.0e-6);
    }

    #[test]
    fn tile_samples_repeat_on_both_map_axes() {
        let period = i64::from(WRAPPED_MAP_TILES);
        let quarter = period / 4;
        let half = period / 2;
        for (x, y) in [
            (0, 0),
            (17, quarter - 1),
            (half, half + 1),
            (period - 1, 3 * quarter - 1),
        ] {
            let direction = wrapped_tile_direction(x, y);
            assert!(direction.distance(wrapped_tile_direction(x + period, y)) < 1.0e-6);
            assert!(direction.distance(wrapped_tile_direction(x, y + period)) < 1.0e-6);
        }
    }

    #[test]
    fn tile_samples_are_continuous_across_a_pole() {
        let quarter = i64::from(WRAPPED_MAP_TILES / 4);
        let half = i64::from(WRAPPED_MAP_TILES / 2);
        let before = wrapped_tile_direction(12, quarter - 1);
        let after = wrapped_tile_direction(12 + half, quarter);
        assert!(before.distance(after) < 1.0e-5);
    }
}
