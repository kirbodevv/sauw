use bevy::prelude::*;

use crate::{
    constants::TILE_SIZE,
    game::{
        GameState,
        player::{Player, movement::PlayerInputState, planetary_position::PlanetaryPosition},
        world::ChunkCoord,
    },
};

#[derive(Component)]
struct PlanetDebugOverlay;

fn spawn_planet_debug_overlay(mut commands: Commands) {
    commands.spawn((
        PlanetDebugOverlay,
        Text::new(""),
        TextFont {
            font_size: 16.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(12.0),
            top: Val::Px(12.0),
            width: Val::Px(360.0),
            padding: UiRect::all(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
        Visibility::Hidden,
    ));
}

fn toggle_planet_debug(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut overlay: Single<&mut Visibility, With<PlanetDebugOverlay>>,
) {
    if keyboard.just_pressed(KeyCode::F5) {
        **overlay = if **overlay == Visibility::Hidden {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

fn update_planet_debug(
    mut overlay: Single<&mut Text, With<PlanetDebugOverlay>>,
    player: Single<(&Transform, &PlanetaryPosition), With<Player>>,
    input: Res<PlayerInputState>,
) {
    let (transform, planetary_position) = player.into_inner();
    let map_position = transform.translation.xy();
    let direction = planetary_position.direction;
    let longitude = direction.y.atan2(direction.x);
    let latitude = direction.z.clamp(-1.0, 1.0).asin();
    let chunk = ChunkCoord::from_world_pos(map_position.x, map_position.y);
    overlay.0 = format!(
        "Local chart: x={:.1}, y={:.1}\nTile: ({}, {})  Chunk: ({}, {})\nLatitude: {:.2}°  Longitude: {:.2}°\nMove input: ({:.1}, {:.1})",
        map_position.x,
        map_position.y,
        (map_position.x / TILE_SIZE).floor() as i32,
        (map_position.y / TILE_SIZE).floor() as i32,
        chunk.x,
        chunk.y,
        latitude.to_degrees(),
        longitude.to_degrees(),
        input.move_direction.x,
        input.move_direction.y,
    );
}

pub struct PlanetDebugOverlayPlugin;

impl Plugin for PlanetDebugOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Gaming), spawn_planet_debug_overlay)
            .add_systems(
                Update,
                (toggle_planet_debug, update_planet_debug)
                    .chain()
                    .run_if(in_state(GameState::Gaming)),
            )
            .insert_resource(PlayerInputState::default());
    }
}
