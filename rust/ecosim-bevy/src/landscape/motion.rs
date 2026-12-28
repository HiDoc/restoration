//! Wind, water and animal movement; presentation only.

use super::LandscapeView;
use super::fauna::WildlifeVisual;
use super::habitat::{LandscapeWater, WindSway};
use super::terrain::axial_to_world;
use bevy::prelude::*;

#[derive(Resource, Default)]
pub(super) struct FaunaMotionClock(pub(super) f32);

#[allow(clippy::type_complexity)]
pub(super) fn animate_landscape(
    time: Res<Time>,
    view: Res<LandscapeView>,
    mut fauna_clock: ResMut<FaunaMotionClock>,
    mut wind: Query<
        (&WindSway, &mut Transform),
        (
            With<WindSway>,
            Without<LandscapeWater>,
            Without<WildlifeVisual>,
        ),
    >,
    mut water: Query<
        (&LandscapeWater, &mut Transform),
        (
            With<LandscapeWater>,
            Without<WindSway>,
            Without<WildlifeVisual>,
        ),
    >,
    mut animals: Query<
        (&WildlifeVisual, &mut Transform),
        (
            With<WildlifeVisual>,
            Without<WindSway>,
            Without<LandscapeWater>,
        ),
    >,
) {
    let t = time.elapsed_secs();
    if !view.paused && !view.reduced_motion {
        fauna_clock.0 += time.delta_secs() * view.speed.max(1) as f32;
    }
    for (sway, mut transform) in &mut wind {
        transform.rotation = if view.reduced_motion {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_z((t * 1.05 + sway.phase).sin() * sway.amount)
        };
    }
    for (surface, mut transform) in &mut water {
        if view.reduced_motion {
            transform.scale = Vec3::splat(surface.base_scale);
            transform.translation.y = surface.base_y;
            continue;
        }
        let ripple = (t * 1.6 + surface.phase).sin();
        let scale = surface.base_scale * (1.0 + ripple * 0.018);
        transform.scale.x = scale;
        transform.scale.z = scale;
        transform.translation.y = surface.base_y + ripple * 0.012;
    }
    if view.reduced_motion {
        return;
    }
    for (animal, mut transform) in &mut animals {
        let wobble = fauna_clock.0 * 0.7 + animal.phase;
        let (x, z) = axial_to_world(animal.q, animal.r);
        transform.translation.x = x + wobble.cos() * 1.15;
        transform.translation.z = z + wobble.sin() * 1.05;
        transform.translation.y =
            animal.base_height + animal.height_offset + 0.18 * (wobble * 1.7).sin();
        if matches!(
            animal.group.as_str(),
            "bird" | "bee" | "bumblebee" | "hoverfly" | "butterfly" | "moth"
        ) {
            transform.rotation = Quat::from_rotation_y(-wobble.sin() * 0.18);
        } else {
            transform.rotation = Quat::IDENTITY;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::MinimalPlugins;

    #[test]
    fn animation_queries_validate_without_a_renderer_or_gpu() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<LandscapeView>()
            .init_resource::<FaunaMotionClock>()
            .add_systems(Update, animate_landscape);

        app.update();
    }
}
