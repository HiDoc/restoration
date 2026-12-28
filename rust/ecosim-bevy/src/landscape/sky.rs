//! Daylight: the sky that lights the scene, the sun and its shadows, and the colour grade.

use super::{LandscapeOverlay, LandscapeView};
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::camera::Exposure;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::{
    Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder,
    DirectionalLightShadowMap, ShadowFilteringMethod,
};
use bevy::pbr::{AtmosphereSettings, ScreenSpaceAmbientOcclusion};
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};

/// The map is far smaller than a real landscape. Shrinking the planet by this factor thickens the
/// air to match, so that the ground fades into the sky before the horizon.
const HAZE: f32 = 9.0;

/// What the camera needs to see the sky, be lit by it, and keep soft shadows steady.
pub(super) fn daylight_camera() -> impl Bundle {
    (
        AtmosphereSettings::default(),
        AtmosphereEnvironmentMapLight {
            // Half the default: twice the frame rate, no visible difference. 128 renders black.
            size: UVec2::splat(256),
            // Brighter than physical, so that hexes stay readable in the shade.
            intensity: 1.7,
            ..default()
        },
        Exposure { ev100: 13.0 },
        Tonemapping::AcesFitted,
        Msaa::Off,
        TemporalAntiAliasing::default(),
        ScreenSpaceAmbientOcclusion::default(),
        ShadowFilteringMethod::Temporal,
    )
}

pub(super) fn setup_daylight(
    mut commands: Commands,
    mut mediums: ResMut<Assets<ScatteringMedium>>,
) {
    let atmosphere = Atmosphere::earth(mediums.add(ScatteringMedium::earth(256, 256)));
    let planet = Transform::from_xyz(0.0, -atmosphere.inner_radius / HAZE, 0.0)
        .with_scale(Vec3::splat(1.0 / HAZE));
    commands.spawn((atmosphere, planet, GlobalTransform::from(planet)));

    commands.insert_resource(DirectionalLightShadowMap { size: 4096 });
    commands.spawn((
        DirectionalLight {
            illuminance: 130_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 45.0,
            maximum_distance: 220.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-52.0, 46.0, 22.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Warms the habitat view a little. The data overlays stay ungraded: their colours carry meaning.
pub(super) fn grade_colors(view: Res<LandscapeView>, mut cameras: Query<&mut ColorGrading>) {
    if !view.is_changed() {
        return;
    }
    let grading = if view.overlay == LandscapeOverlay::Habitat {
        ColorGrading {
            global: ColorGradingGlobal {
                temperature: 0.008,
                post_saturation: 1.06,
                ..default()
            },
            midtones: ColorGradingSection {
                contrast: 1.04,
                ..default()
            },
            ..default()
        }
    } else {
        ColorGrading::default()
    };
    for mut camera in &mut cameras {
        *camera = grading.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::MinimalPlugins;
    use bevy::asset::AssetApp;
    use bevy::camera::visibility::RenderLayers;

    #[test]
    fn the_sun_shines_on_the_models_so_that_they_cast_shadows() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<ScatteringMedium>()
            .add_systems(Startup, setup_daylight);
        app.update();

        // The meshes inside a loaded model carry no layer of their own.
        let model_layers = RenderLayers::default();
        let world = app.world_mut();
        let (sun, layers) = world
            .query::<(&DirectionalLight, Option<&RenderLayers>)>()
            .single(world)
            .unwrap();
        assert!(sun.shadow_maps_enabled);
        assert!(layers.unwrap_or_default().intersects(&model_layers));
    }

    #[test]
    fn only_the_habitat_view_is_graded() {
        let mut app = App::new();
        app.init_resource::<LandscapeView>()
            .add_systems(Update, grade_colors);
        let camera = app.world_mut().spawn(ColorGrading::default()).id();
        let mut saturation = |overlay| {
            app.world_mut().resource_mut::<LandscapeView>().overlay = overlay;
            app.update();
            let grading = app.world().get::<ColorGrading>(camera).unwrap();
            grading.global.post_saturation
        };
        assert_ne!(saturation(LandscapeOverlay::Habitat), 1.0);
        assert_eq!(saturation(LandscapeOverlay::Moisture), 1.0);
    }
}
