//! Pollen over flowering hexes and mist over standing water.

use super::LandscapeView;
use super::camera::LandscapeCamera;
use super::habitat::{ground_clump_counts, has_open_water, patch_offset};
use super::terrain::stable_phase;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use ecosim_restoration::TileSnapshot;

const PUFF_SIZE: u32 = 64;
const MAX_POLLEN: usize = 8;
const MIST_PUFFS: usize = 4;

#[derive(Resource, Default)]
pub(super) struct ParticleLook {
    quad: Handle<Mesh>,
    pollen: Handle<StandardMaterial>,
    mist: Handle<StandardMaterial>,
}

/// A soft dot that faces the camera and wanders around its resting place.
#[derive(Component)]
pub(super) struct Particle {
    rest: Vec3,
    reach: Vec3,
    pace: f32,
    phase: f32,
}

/// Seconds of drifting so far; stands still while the game is paused or motion is reduced.
#[derive(Resource, Default)]
pub(super) struct DriftClock(f32);

pub(super) fn setup_particles(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let puff = images.add(soft_dot());
    let mut material = |color| {
        materials.add(StandardMaterial {
            base_color: color,
            base_color_texture: Some(puff.clone()),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })
    };
    commands.insert_resource(ParticleLook {
        pollen: material(Color::srgba(1.0, 0.93, 0.62, 0.9)),
        mist: material(Color::srgba(0.86, 0.92, 0.95, 0.16)),
        quad: meshes.add(Rectangle::default()),
    });
}

fn soft_dot() -> Image {
    let center = (PUFF_SIZE as f32 - 1.0) / 2.0;
    let data = (0..PUFF_SIZE * PUFF_SIZE)
        .flat_map(|index| {
            let offset = Vec2::new((index % PUFF_SIZE) as f32, (index / PUFF_SIZE) as f32) - center;
            let density = (1.0 - offset.length() / center).max(0.0);
            [255, 255, 255, (density * density * 255.0) as u8]
        })
        .collect();
    Image::new(
        Extent3d {
            width: PUFF_SIZE,
            height: PUFF_SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub(super) fn spawn_tile_particles(
    commands: &mut Commands,
    look: &ParticleLook,
    parent: Entity,
    tile: &TileSnapshot,
) {
    let mut spawn = |material: &Handle<StandardMaterial>, size: f32, particle: Particle| {
        commands.spawn((
            Mesh3d(look.quad.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(particle.rest).with_scale(Vec3::splat(size)),
            particle,
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(parent),
        ));
    };
    let phase = |salt: usize| stable_phase(&tile.id, tile.q, tile.r, 101 + salt as u32);
    let pollen = ground_clump_counts(tile).0.min(MAX_POLLEN);
    for index in 0..pollen {
        spawn(
            &look.pollen,
            0.11,
            Particle {
                rest: patch_offset(tile, index, pollen, 97)
                    + Vec3::Y * (0.7 + 0.25 * index as f32 % 1.5),
                reach: Vec3::new(0.9, 0.35, 0.9),
                pace: 0.35,
                phase: phase(index),
            },
        );
    }
    if has_open_water(tile) {
        for index in 0..MIST_PUFFS {
            spawn(
                &look.mist,
                3.4,
                Particle {
                    rest: patch_offset(tile, index, MIST_PUFFS, 89) * 0.7 + Vec3::Y * 0.75,
                    reach: Vec3::new(0.7, 0.12, 0.7),
                    pace: 0.12,
                    phase: phase(50 + index),
                },
            );
        }
    }
}

pub(super) fn drift_particles(
    time: Res<Time>,
    view: Res<LandscapeView>,
    camera: Single<&Transform, (With<LandscapeCamera>, Without<Particle>)>,
    mut clock: ResMut<DriftClock>,
    mut particles: Query<(&Particle, &mut Transform)>,
) {
    if !view.paused && !view.reduced_motion {
        clock.0 += time.delta_secs();
    }
    for (particle, mut transform) in &mut particles {
        let turn = clock.0 * particle.pace + particle.phase;
        let wander = Vec3::new(turn.cos(), (turn * 1.7).sin(), (turn * 0.8).sin());
        transform.translation = particle.rest + wander * particle.reach;
        transform.rotation = camera.rotation;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::MinimalPlugins;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn position_after_a_second(view: LandscapeView) -> Vec3 {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1)))
            .insert_resource(view)
            .init_resource::<DriftClock>()
            .add_systems(Update, drift_particles);
        app.world_mut()
            .spawn((Transform::default(), LandscapeCamera));
        let particle = app
            .world_mut()
            .spawn((
                Transform::default(),
                Particle {
                    rest: Vec3::ZERO,
                    reach: Vec3::ONE,
                    pace: 1.0,
                    phase: 0.0,
                },
            ))
            .id();
        app.update();
        app.update();
        app.world().get::<Transform>(particle).unwrap().translation
    }

    #[test]
    fn particles_drift_only_while_the_game_runs_with_full_motion() {
        let still = Vec3::X;
        let paused = LandscapeView {
            paused: true,
            ..default()
        };
        let reduced = LandscapeView {
            reduced_motion: true,
            ..default()
        };
        assert_ne!(position_after_a_second(LandscapeView::default()), still);
        assert_eq!(position_after_a_second(paused), still);
        assert_eq!(position_after_a_second(reduced), still);
    }
}
