//! Three dimensional landscape presentation for the restoration workbench.
//!
//! The simulation remains authoritative: [`LandscapeView`] is only a render
//! projection of snapshots supplied by the app. In particular, animal scenes
//! are created only from fauna presences supplied by the ecology layer.

mod audit;
mod camera;
mod fauna;
mod habitat;
mod motion;
mod particles;
mod picking;
mod scene;
mod sky;
mod surfaces;
mod terrain;

pub use audit::LandscapeAssetAudit;
pub(crate) use camera::LandscapeCamera;
pub use camera::LandscapeCameraReport;
pub use terrain::tile_world_center;

use audit::{audit_landscape_assets, load_landscape_asset_audit};
use bevy::prelude::*;
use camera::{LandscapeCameraState, landscape_camera_controls};
use ecosim_restoration::TileSnapshot;
use fauna::{setup_fauna_animations, start_landscape_animations, sync_fauna_animation_controls};
use motion::{FaunaMotionClock, animate_landscape};
use particles::{DriftClock, drift_particles, setup_particles};
use picking::pick_landscape_tile;
use scene::{setup_landscape, sync_landscape};
use sky::{grade_colors, setup_daylight};
use surfaces::refine_model_materials;

/// Color treatment applied to the landscape by the workbench overlay buttons.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LandscapeOverlay {
    #[default]
    Habitat,
    Vitality,
    Moisture,
    Pollution,
}

/// Render input refreshed by the app after simulation changes or interventions.
#[derive(Resource, Clone, Debug, Default)]
pub struct LandscapeView {
    pub tiles: Vec<TileSnapshot>,
    pub selected_tile: Option<String>,
    pub overlay: LandscapeOverlay,
    pub paused: bool,
    pub reduced_motion: bool,
    pub speed: u32,
}

#[derive(Message, Clone, Debug, Eq, PartialEq)]
pub struct LandscapeTilePicked {
    pub tile_id: String,
}

#[derive(Message, Clone, Copy, Debug, Eq, PartialEq)]
pub enum LandscapeCameraRequest {
    FocusSelected,
    Overview,
}

#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum LandscapeSystems {
    Input,
    Project,
    Animate,
}

/// Camera and scene setup is kept in a plugin so the UI can retain its own
/// independent overlay and controls.
pub struct LandscapePlugin;

impl Plugin for LandscapePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LandscapeView>()
            .init_resource::<LandscapeCameraState>()
            .init_resource::<LandscapeCameraReport>()
            .init_resource::<FaunaMotionClock>()
            .init_resource::<DriftClock>()
            .init_resource::<LandscapeAssetAudit>()
            .add_message::<LandscapeTilePicked>()
            .add_message::<LandscapeCameraRequest>()
            .configure_sets(
                Update,
                (
                    LandscapeSystems::Input,
                    LandscapeSystems::Project,
                    LandscapeSystems::Animate,
                )
                    .chain(),
            )
            .add_systems(
                Startup,
                (
                    setup_landscape,
                    setup_daylight,
                    setup_particles,
                    load_landscape_asset_audit,
                    setup_fauna_animations,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (landscape_camera_controls, pick_landscape_tile)
                    .chain()
                    .in_set(LandscapeSystems::Input),
            )
            .add_systems(Update, sync_landscape.in_set(LandscapeSystems::Project))
            .add_systems(
                Update,
                (animate_landscape, audit_landscape_assets)
                    .chain()
                    .in_set(LandscapeSystems::Animate),
            )
            .add_systems(
                Update,
                (
                    sync_fauna_animation_controls,
                    drift_particles,
                    refine_model_materials,
                    grade_colors,
                )
                    .in_set(LandscapeSystems::Animate),
            )
            .add_observer(start_landscape_animations);
    }
}
