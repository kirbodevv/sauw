use bevy::prelude::*;
use bevy_rapier2d::{
    plugin::{RapierConfiguration, context::RapierContextSimulation},
    rapier::geometry::{BroadPhaseBvh, BvhOptimizationStrategy},
};

pub fn configure_physics(
    mut rapier_config: Query<&mut RapierConfiguration>,
    mut rapier_context: Query<&mut RapierContextSimulation>,
) {
    if let Ok(mut rapier_config) = rapier_config.single_mut() {
        rapier_config.gravity = Vec2::ZERO;
    }

    if let Ok(mut context) = rapier_context.single_mut() {
        context.broad_phase =
            BroadPhaseBvh::with_optimization_strategy(BvhOptimizationStrategy::None);
    }
}

pub struct PhysicsSetupPlugin;

impl Plugin for PhysicsSetupPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, configure_physics);
    }
}
