use bevy::prelude::*;

use crate::game::{
    drop::components::Drop,
    player::Player,
    world::{camera::MainCamera, sphere::wrap_map_position},
};

pub fn camera_follow(
    time: Res<Time>,
    mut camera: Single<&mut Transform, (With<MainCamera>, Without<Player>)>,
    mut player: Single<&mut Transform, (With<Player>, Without<MainCamera>)>,
    mut drops: Query<&mut Transform, (With<Drop>, Without<Player>, Without<MainCamera>)>,
) {
    let old_position = player.translation.xy();
    let wrapped_position = wrap_map_position(old_position);
    let shift = old_position - wrapped_position;
    if shift != Vec2::ZERO {
        player.translation.x = wrapped_position.x;
        player.translation.y = wrapped_position.y;
        camera.translation.x -= shift.x;
        camera.translation.y -= shift.y;
        for mut transform in &mut drops {
            transform.translation.x -= shift.x;
            transform.translation.y -= shift.y;
        }
    }

    let target = Vec3::new(player.translation.x, player.translation.y, 100.0);
    let speed = 5.0;
    camera.translation = camera.translation.lerp(target, speed * time.delta_secs());
}
