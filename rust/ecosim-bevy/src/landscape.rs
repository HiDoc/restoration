//! Three dimensional landscape presentation for the restoration workbench.
//!
//! The simulation remains authoritative: [`LandscapeView`] is only a render
//! projection of snapshots supplied by the app. In particular, animal scenes
//! are created only from fauna presences supplied by the ecology layer.

use std::collections::BTreeMap;

use crate::app::UiSurface;
use bevy::camera::{Hdr, visibility::RenderLayers};
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;
use bevy::{
    asset::{RecursiveDependencyLoadState, RenderAssetUsages},
    color::Mix,
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{MouseMotion, MouseWheel},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    world_serialization::{WorldAsset, WorldInstanceReady},
};
use ecosim_restoration::TileSnapshot;

const HEX_RADIUS: f32 = 5.0;
const SQRT_3: f32 = 1.732_050_8;
const TERRAIN_LAYERS: usize = 1;
const TERRAIN_EDGE_SUBDIVISIONS: usize = 6;
const WORKBENCH_SIDEBAR_WIDTH: f32 = 235.0;
const CAMERA_FOV: f32 = 50.0_f32.to_radians();
const CAMERA_MIN_DISTANCE: f32 = 8.0;
const CAMERA_MAX_DISTANCE: f32 = 260.0;
const CAMERA_MIN_PITCH: f32 = 20.0_f32.to_radians();
const CAMERA_MAX_PITCH: f32 = 78.0_f32.to_radians();
const CAMERA_SMOOTHING_SECONDS: f32 = 0.12;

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

/// Runtime GLB load audit; useful for native captures and browser diagnostics.
#[derive(Resource, Clone, Debug, Default)]
pub struct LandscapeAssetAudit {
    pub loaded: usize,
    pub loaded_model_files: usize,
    pub expected_model_files: usize,
    pub pending: usize,
    pub failed: Vec<String>,
    pub active_animation_players: usize,
    pub renderable_animals: usize,
    pub spawned_habitat_models: usize,
    pub terrain_tiles: usize,
    pub animation_time_sum: f32,
    pub animal_world_positions: Vec<LandscapeAnimalSample>,
    pub habitat_model_counts: BTreeMap<String, usize>,
    pub animated_species: BTreeMap<String, usize>,
}

#[derive(Clone, Debug)]
pub struct LandscapeAnimalSample {
    pub species_id: String,
    pub world_position: [f32; 3],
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
                sync_fauna_animation_controls.in_set(LandscapeSystems::Animate),
            )
            .add_observer(start_landscape_animations);
    }
}

#[derive(Component)]
pub(crate) struct LandscapeCamera;

#[derive(Component)]
struct LandscapeGroundBackdrop;

/// Smoothed camera pose exposed for browser/native diagnostics and UI tooling.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct LandscapeCameraReport {
    pub target: [f32; 3],
    pub distance: f32,
    pub yaw_radians: f32,
    pub pitch_radians: f32,
    pub vertical_fov_radians: f32,
    pub dragging: bool,
    pub drag_mode: Option<CameraDragMode>,
    pub perspective: bool,
}

impl Default for LandscapeCameraReport {
    fn default() -> Self {
        Self {
            target: [-10.0, 0.0, 0.0],
            distance: 100.0,
            yaw_radians: -0.35,
            pitch_radians: 0.88,
            vertical_fov_radians: CAMERA_FOV,
            dragging: false,
            drag_mode: None,
            perspective: true,
        }
    }
}

#[derive(Resource)]
struct LandscapeCameraState {
    // Input and requests update the logical pose; the rendered pose eases toward it.
    target: Vec3,
    distance: f32,
    max_distance: f32,
    yaw: f32,
    pitch: f32,
    rendered_target: Vec3,
    rendered_distance: f32,
    rendered_yaw: f32,
    rendered_pitch: f32,
    drag_mode: Option<CameraDragMode>,
    drag_button: Option<MouseButton>,
    overview_fitted: bool,
    in_overview: bool,
    viewport_size: Vec2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CameraDragMode {
    Orbit,
    Pan,
}

#[derive(Resource, Default)]
struct FaunaMotionClock(f32);

impl Default for LandscapeCameraState {
    fn default() -> Self {
        Self {
            target: Vec3::new(-10.0, 0.0, 0.0),
            distance: 100.0,
            max_distance: CAMERA_MAX_DISTANCE,
            yaw: -0.35,
            pitch: 0.88,
            rendered_target: Vec3::new(-10.0, 0.0, 0.0),
            rendered_distance: 100.0,
            rendered_yaw: -0.35,
            rendered_pitch: 0.88,
            drag_mode: None,
            drag_button: None,
            overview_fitted: false,
            in_overview: true,
            viewport_size: Vec2::ZERO,
        }
    }
}

#[derive(Component)]
struct LandscapeTileVisual {
    id: String,
    terrain_signature: u64,
    habitat_signature: u64,
    mesh: Handle<Mesh>,
}

#[derive(Component)]
struct LandscapeSelection;

#[derive(Component)]
struct LandscapeWater {
    phase: f32,
    base_y: f32,
    base_scale: f32,
}

#[derive(Component)]
struct WindSway {
    phase: f32,
    amount: f32,
}

#[derive(Component)]
struct WildlifeVisual {
    species_id: String,
    group: String,
    q: i32,
    r: i32,
    representative: usize,
    phase: f32,
    base_height: f32,
    height_offset: f32,
}

#[derive(Component, Clone)]
struct AnimationToPlay {
    graph: Handle<AnimationGraph>,
    node: AnimationNodeIndex,
}

#[derive(Component)]
struct ActiveLandscapeAnimation(AnimationNodeIndex);

#[derive(Component)]
struct HabitatAsset(Handle<WorldAsset>);

#[derive(Resource)]
struct LandscapeMaterials {
    ground: Handle<StandardMaterial>,
    selected: Handle<StandardMaterial>,
}

#[derive(Resource)]
struct LandscapeModels(Vec<(&'static str, Handle<WorldAsset>)>);

#[derive(Resource, Default)]
struct FaunaAnimations {
    bird: Option<AnimationToPlay>,
    duck: Option<AnimationToPlay>,
    beaver: Option<AnimationToPlay>,
    bee: Option<AnimationToPlay>,
    butterfly: Option<AnimationToPlay>,
}

fn setup_fauna_animations(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let build = |path: &'static str, graphs: &mut Assets<AnimationGraph>| {
        let (graph, node) =
            AnimationGraph::from_clip(assets.load(GltfAssetLabel::Animation(0).from_asset(path)));
        AnimationToPlay {
            graph: graphs.add(graph),
            node,
        }
    };
    commands.insert_resource(FaunaAnimations {
        bird: Some(build("landscape/bird.glb", &mut graphs)),
        duck: Some(build("landscape/duck.glb", &mut graphs)),
        beaver: Some(build("landscape/beaver.glb", &mut graphs)),
        bee: Some(build("landscape/bee.glb", &mut graphs)),
        butterfly: Some(build("landscape/butterfly.glb", &mut graphs)),
    });
}

fn animation_for_fauna<'a>(
    animations: &'a FaunaAnimations,
    group: &str,
    species_id: &str,
) -> Option<&'a AnimationToPlay> {
    match group {
        "bee" | "bumblebee" | "hoverfly" => animations.bee.as_ref(),
        "butterfly" | "moth" => animations.butterfly.as_ref(),
        "duck" | "waterfowl" => animations.duck.as_ref(),
        "beaver" => animations.beaver.as_ref(),
        "mammal" if species_id.contains("beaver") => animations.beaver.as_ref(),
        "bird" => animations.bird.as_ref(),
        _ => None,
    }
}

fn start_landscape_animations(
    ready: On<WorldInstanceReady>,
    animation_to_play: Query<&AnimationToPlay>,
    children: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
    mut commands: Commands,
) {
    let Ok(animation) = animation_to_play.get(ready.entity) else {
        return;
    };
    for entity in std::iter::once(ready.entity).chain(children.iter_descendants(ready.entity)) {
        let Ok(mut player) = players.get_mut(entity) else {
            continue;
        };
        player.play(animation.node).repeat();
        commands.entity(entity).insert((
            AnimationGraphHandle(animation.graph.clone()),
            ActiveLandscapeAnimation(animation.node),
        ));
    }
}

fn load_landscape_asset_audit(mut commands: Commands, assets: Res<AssetServer>) {
    let paths = [
        "landscape/oak.glb",
        "landscape/birch.glb",
        "landscape/conifer.glb",
        "landscape/willow.glb",
        "landscape/pond.glb",
        "landscape/shrub.glb",
        "landscape/grass.glb",
        "landscape/flowers.glb",
        "landscape/reeds.glb",
        "landscape/rocks.glb",
        "landscape/dead_tree.glb",
        "landscape/log.glb",
        "landscape/mushrooms.glb",
        "landscape/nest_box.glb",
        "landscape/bird.glb",
        "landscape/duck.glb",
        "landscape/butterfly.glb",
        "landscape/bee.glb",
        "landscape/beaver.glb",
    ];
    commands.insert_resource(LandscapeModels(
        paths
            .into_iter()
            .map(|path| (path, assets.load(GltfAssetLabel::Scene(0).from_asset(path))))
            .collect(),
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn audit_landscape_assets(
    assets: Res<AssetServer>,
    models: Option<Res<LandscapeModels>>,
    players: Query<(Entity, &AnimationPlayer)>,
    children: Query<&Children>,
    animals: Query<(
        Entity,
        &WildlifeVisual,
        &WorldAssetRoot,
        Option<&Visibility>,
        &GlobalTransform,
    )>,
    habitat: Query<(&HabitatAsset, Option<&Visibility>)>,
    tiles: Query<(), With<LandscapeTileVisual>>,
    mut audit: ResMut<LandscapeAssetAudit>,
    mut last_report: Local<Option<(usize, usize, usize, usize, usize, Vec<String>)>>,
) {
    audit.active_animation_players = 0;
    audit.animation_time_sum = 0.0;
    for (_, player) in &players {
        for (_, animation) in player.playing_animations() {
            audit.active_animation_players += 1;
            audit.animation_time_sum += animation.seek_time();
        }
    }
    audit.animal_world_positions.clear();
    audit.animated_species.clear();
    for (animal_entity, visual, root, visibility, transform) in &animals {
        if visibility.is_some_and(|visibility| *visibility == Visibility::Hidden)
            || !assets.is_loaded_with_dependencies(root.0.id())
        {
            continue;
        }
        audit.animal_world_positions.push(LandscapeAnimalSample {
            species_id: visual.species_id.clone(),
            world_position: transform.translation().to_array(),
        });
        let root_is_animated = players
            .get(animal_entity)
            .is_ok_and(|(_, player)| player.playing_animations().next().is_some());
        let child_is_animated = children.iter_descendants(animal_entity).any(|entity| {
            players
                .get(entity)
                .is_ok_and(|(_, player)| player.playing_animations().next().is_some())
        });
        if root_is_animated || child_is_animated {
            *audit
                .animated_species
                .entry(visual.species_id.clone())
                .or_default() += 1;
        }
    }
    audit.renderable_animals = audit.animal_world_positions.len();
    audit.habitat_model_counts.clear();
    for (asset, visibility) in &habitat {
        if visibility.is_some_and(|visibility| *visibility == Visibility::Hidden)
            || !assets.is_loaded_with_dependencies(asset.0.id())
        {
            continue;
        }
        let Some(model) = assets.get_path(asset.0.id()).and_then(|path| {
            path.path()
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        }) else {
            continue;
        };
        *audit.habitat_model_counts.entry(model).or_default() += 1;
    }
    audit.spawned_habitat_models = audit.habitat_model_counts.values().sum();
    audit.terrain_tiles = tiles.iter().count();
    let Some(models) = models else {
        return;
    };
    let mut failed = Vec::new();
    let mut loaded = 0;
    let mut pending = 0;
    for (path, handle) in &models.0 {
        match assets.get_recursive_dependency_load_state(handle.id()) {
            Some(RecursiveDependencyLoadState::Loaded) => loaded += 1,
            Some(RecursiveDependencyLoadState::Failed(_)) => failed.push((*path).to_owned()),
            _ => pending += 1,
        }
    }
    audit.loaded = loaded;
    audit.loaded_model_files = loaded;
    audit.expected_model_files = models.0.len();
    audit.pending = pending;
    audit.failed = failed;
    let report_state = (
        loaded,
        audit.active_animation_players,
        audit.renderable_animals,
        audit.spawned_habitat_models,
        audit.terrain_tiles,
        audit.failed.clone(),
    );
    if pending == 0 && last_report.as_ref() != Some(&report_state) {
        info!(
            "EcoSim landscape GLB audit: {loaded}/{} loaded, failed={:?}, animals={}, habitat models={}, terrain tiles={}, active animation players={}, animation time={:.2}s",
            models.0.len(),
            audit.failed,
            audit.renderable_animals,
            audit.spawned_habitat_models,
            audit.terrain_tiles,
            audit.active_animation_players,
            audit.animation_time_sum
        );
        *last_report = Some(report_state);
    }
}

fn setup_landscape(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(LandscapeMaterials {
        ground: materials.add(StandardMaterial {
            perceptual_roughness: 0.96,
            metallic: 0.0,
            ..default()
        }),
        selected: materials.add(StandardMaterial {
            base_color: Color::srgba(0.95, 0.72, 0.24, 0.84),
            emissive: LinearRgba::new(0.17, 0.08, 0.0, 1.0),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.7,
            ..default()
        }),
    });

    commands.spawn((
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(Color::srgb(0.13, 0.22, 0.16)),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: CAMERA_FOV,
            near: 0.1,
            far: 1_000.0,
            ..default()
        }),
        Hdr,
        Tonemapping::AcesFitted,
        Transform::from_xyz(0.0, 54.0, 54.0).looking_at(Vec3::ZERO, Vec3::Y),
        LandscapeCamera,
        RenderLayers::from_layers(&[0, TERRAIN_LAYERS]),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 14_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-40.0, 65.0, 22.0).looking_at(Vec3::ZERO, Vec3::Y),
        RenderLayers::layer(TERRAIN_LAYERS),
    ));
    commands.spawn((
        PointLight {
            intensity: 1_700_000.0,
            range: 220.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(2.0, 70.0, -5.0),
        RenderLayers::layer(TERRAIN_LAYERS),
    ));

    let ground_mesh = meshes.add(plane_mesh(5_000.0, 5_000.0));
    let ground_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.13, 0.22, 0.16),
        perceptual_roughness: 1.0,
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(ground_mesh),
        MeshMaterial3d(ground_material),
        Transform::from_xyz(0.0, -0.38, 0.0),
        LandscapeGroundBackdrop,
        RenderLayers::layer(TERRAIN_LAYERS),
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_landscape(
    mut commands: Commands,
    view: Res<LandscapeView>,
    assets: Res<AssetServer>,
    fauna_animations: Res<FaunaAnimations>,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Res<LandscapeMaterials>,
    mut tile_query: Query<
        (Entity, &mut LandscapeTileVisual, &mut Transform),
        With<LandscapeTileVisual>,
    >,
    habitat_roots: Query<(Entity, &ChildOf), Or<(With<HabitatAsset>, With<LandscapeWater>)>>,
    mut selection_query: Query<
        (Entity, &mut Transform),
        (With<LandscapeSelection>, Without<LandscapeTileVisual>),
    >,
    mut fauna_query: Query<
        (Entity, &mut WildlifeVisual, &mut Transform),
        (
            With<WildlifeVisual>,
            Without<LandscapeTileVisual>,
            Without<LandscapeSelection>,
        ),
    >,
) {
    if !view.is_changed() {
        return;
    }

    let mut remaining: BTreeMap<String, Entity> = tile_query
        .iter_mut()
        .map(|(entity, visual, _)| (visual.id.clone(), entity))
        .collect();
    for tile in &view.tiles {
        let terrain_signature = terrain_signature(tile, &view.tiles, view.overlay);
        let habitat_signature = habitat_signature(tile);
        if let Some(entity) = remaining.remove(&tile.id) {
            let mut habitat_changed = false;
            if let Ok((_, mut visual, mut transform)) = tile_query.get_mut(entity) {
                if visual.terrain_signature != terrain_signature {
                    let updated = terrain_hex_mesh(tile, &view.tiles, view.overlay);
                    if let Some(mut current) = meshes.get_mut(visual.mesh.id()) {
                        *current = updated;
                    } else {
                        visual.mesh = meshes.add(updated);
                        commands.entity(entity).insert(Mesh3d(visual.mesh.clone()));
                    }
                    transform.translation = tile_world_center(tile);
                    visual.terrain_signature = terrain_signature;
                }
                if visual.habitat_signature != habitat_signature {
                    visual.habitat_signature = habitat_signature;
                    habitat_changed = true;
                }
            }
            if habitat_changed {
                for (child, parent) in &habitat_roots {
                    if parent.0 == entity {
                        commands.entity(child).despawn();
                    }
                }
                spawn_tile_habitat(&mut commands, &assets, entity, tile);
                spawn_tile_water(&mut commands, &assets, entity, tile);
            }
            continue;
        }
        let center = tile_world_center(tile);
        let mesh = meshes.add(terrain_hex_mesh(tile, &view.tiles, view.overlay));
        let material = materials.ground.clone();
        let tile_entity = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                Transform::from_translation(center),
                LandscapeTileVisual {
                    id: tile.id.clone(),
                    terrain_signature,
                    habitat_signature,
                    mesh,
                },
                RenderLayers::layer(TERRAIN_LAYERS),
            ))
            .id();
        spawn_tile_habitat(&mut commands, &assets, tile_entity, tile);
        spawn_tile_water(&mut commands, &assets, tile_entity, tile);
    }
    for entity in remaining.into_values() {
        commands.entity(entity).despawn();
    }

    match (view.selected_tile.as_deref(), &view.tiles) {
        (Some(id), tiles) => {
            if let Some(tile) = tiles.iter().find(|tile| tile.id == id) {
                let center = tile_world_center(tile);
                if let Ok((_, mut transform)) = selection_query.single_mut() {
                    transform.translation = center + Vec3::Y * 0.065;
                } else {
                    let mesh = meshes.add(hex_ring_mesh(HEX_RADIUS * 0.94, 0.065));
                    commands.spawn((
                        Mesh3d(mesh),
                        MeshMaterial3d(materials.selected.clone()),
                        Transform::from_translation(center + Vec3::Y * 0.065),
                        LandscapeSelection,
                        RenderLayers::layer(TERRAIN_LAYERS),
                    ));
                }
            }
        }
        _ => {
            for (entity, _) in selection_query.iter_mut() {
                commands.entity(entity).despawn();
            }
        }
    }

    // Keep fauna scene roots stable across ecological ticks. Only spawn or
    // despawn the few representatives when the bounded display count changes.
    let mut existing: BTreeMap<(String, i32, i32, usize), Entity> = fauna_query
        .iter_mut()
        .map(|(entity, visual, _)| {
            (
                (
                    visual.species_id.clone(),
                    visual.q,
                    visual.r,
                    visual.representative,
                ),
                entity,
            )
        })
        .collect();
    for tile in &view.tiles {
        let (x, z) = axial_to_world(tile.q, tile.r);
        for fauna in tile.fauna.iter().filter(|fauna| fauna.abundance > 0.02) {
            let representatives = if fauna.group == "beaver" {
                // The core models one resident beaver, not a density pool.
                1
            } else {
                representative_count(fauna.abundance)
            };
            let Some(asset) = fauna_asset(&fauna.group, &fauna.species_id) else {
                continue;
            };
            for i in 0..representatives {
                let phase = stable_phase(&fauna.species_id, tile.q, tile.r, i as u32);
                let key = (fauna.species_id.clone(), tile.q, tile.r, i);
                if let Some(entity) = existing.remove(&key) {
                    if let Ok((_, mut visual, _)) = fauna_query.get_mut(entity) {
                        visual.group.clone_from(&fauna.group);
                        visual.base_height = tile_height(tile);
                    }
                    continue;
                }
                let local_offset = Vec3::new(phase.cos() * 1.0, 0.0, phase.sin() * 1.0);
                let flight_height = if matches!(
                    fauna.group.as_str(),
                    "bee" | "bumblebee" | "hoverfly" | "butterfly" | "moth" | "bird"
                ) {
                    1.3
                } else if matches!(fauna.group.as_str(), "duck" | "waterfowl") {
                    0.14
                } else if fauna.group == "beaver" {
                    0.22
                } else {
                    0.42
                };
                let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(asset));
                let mut animal_entity = commands.spawn((
                    WorldAssetRoot(scene),
                    Transform::from_translation(
                        Vec3::new(x, tile_height(tile) + flight_height, z) + local_offset,
                    )
                    .with_scale(Vec3::splat(fauna_scale(&fauna.group))),
                    WildlifeVisual {
                        species_id: fauna.species_id.clone(),
                        group: fauna.group.clone(),
                        q: tile.q,
                        r: tile.r,
                        representative: i,
                        phase,
                        base_height: tile_height(tile),
                        height_offset: flight_height,
                    },
                    RenderLayers::layer(TERRAIN_LAYERS),
                ));
                if let Some(animation) =
                    animation_for_fauna(&fauna_animations, &fauna.group, &fauna.species_id)
                {
                    animal_entity.insert(animation.clone());
                }
            }
        }
    }
    for entity in existing.into_values() {
        commands.entity(entity).despawn();
    }
}

fn spawn_tile_habitat(
    commands: &mut Commands,
    assets: &AssetServer,
    parent: Entity,
    tile: &TileSnapshot,
) {
    let wetland = tile.standing_water > 0.12 || tile.biome.to_lowercase().contains("marsh");
    let mut props: Vec<(&str, Vec3, f32, f32)> = Vec::new();
    let live_tree = tile
        .plants
        .iter()
        .filter(|plant| plant.color_category == "tree" || plant.canopy_layer == "canopy")
        .max_by(|left, right| {
            left.height
                .total_cmp(&right.height)
                .then_with(|| left.biomass.total_cmp(&right.biomass))
        });
    if let Some(tree) = live_tree {
        let kind = tree_asset_for_species(&tree.species_id);
        let scale = (0.72 + tree.height as f32 * 0.62).clamp(0.9, 1.28);
        props.push((asset_for(kind), Vec3::new(-1.2, 0.0, 0.15), scale, 0.045));
    } else if tile.deadwood > 0.25 {
        props.push((
            asset_for("dead_tree"),
            Vec3::new(-0.8, 0.0, 0.0),
            0.95,
            0.03,
        ));
    }
    let shrub_count = tile
        .plants
        .iter()
        .filter(|plant| plant.color_category == "shrub")
        .count()
        .min(3);
    for index in 0..shrub_count {
        props.push((
            asset_for("bush"),
            patch_offset(tile, index, shrub_count, 37),
            1.35,
            0.07,
        ));
    }

    let (flower_clumps, grass_clumps) = ground_clump_counts(tile);
    for index in 0..flower_clumps {
        props.push((
            asset_for("flowers"),
            patch_offset(tile, index, flower_clumps, 101),
            1.15,
            0.045,
        ));
    }
    for index in 0..grass_clumps {
        props.push((
            asset_for("grass"),
            patch_offset(tile, index, grass_clumps, 211),
            1.25,
            0.06,
        ));
    }
    if wetland && tile.standing_water > 0.08 {
        props.push((asset_for("reeds"), Vec3::new(1.65, 0.0, 1.05), 1.35, 0.08));
    }
    if tile.nest_box {
        props.push((asset_for("nestbox"), Vec3::new(1.0, 0.0, -1.3), 0.65, 0.0));
    }
    if tile.deadwood > 0.25 && (tile.q + tile.r).rem_euclid(2) == 0 {
        props.push((asset_for("log"), Vec3::new(0.45, 0.0, -1.55), 0.85, 0.0));
    }
    if tile.fungi.iter().any(|fungus| fungus.fruiting) {
        props.push((
            asset_for("mushrooms"),
            Vec3::new(-0.15, 0.0, -1.15),
            0.44,
            0.0,
        ));
    }
    if stable_phase(&tile.id, tile.q, tile.r, 7).sin() > 0.15 {
        props.push((asset_for("rock"), Vec3::new(1.8, 0.0, 0.3), 0.58, 0.0));
    }

    for (asset, offset, scale, sway) in props {
        let wind_component = if sway > 0.0 {
            Some(WindSway {
                phase: stable_phase(asset, tile.q, tile.r, offset.x.to_bits()),
                amount: sway,
            })
        } else {
            None
        };
        let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(asset));
        let mut entity = commands.spawn((
            WorldAssetRoot(scene.clone()),
            Transform::from_translation(offset + Vec3::Y * 0.035).with_scale(Vec3::splat(scale)),
            HabitatAsset(scene),
            ChildOf(parent),
            RenderLayers::layer(TERRAIN_LAYERS),
        ));
        if let Some(wind) = wind_component {
            entity.insert(wind);
        }
    }
}

fn tree_asset_for_species(species_id: &str) -> &'static str {
    let id = species_id.to_ascii_lowercase();
    if id.contains("willow") {
        "willow"
    } else if id.contains("oak") {
        "oak"
    } else if id.contains("conifer") || id.contains("pine") || id.contains("juniper") {
        "conifer"
    } else if id.contains("alder") {
        "oak"
    } else {
        // Alder and other deciduous canopy species use the birch broadleaf
        // silhouette until a species-specific canopy model exists.
        "birch"
    }
}

fn ground_clump_counts(tile: &TileSnapshot) -> (usize, usize) {
    let flowers_biomass: f64 = tile
        .plants
        .iter()
        .filter(|plant| matches!(plant.color_category.as_str(), "flower" | "herb"))
        .map(|plant| plant.biomass.max(0.0))
        .sum();
    let grass_biomass: f64 = tile
        .plants
        .iter()
        .filter(|plant| matches!(plant.color_category.as_str(), "grass" | "fern" | "moss"))
        .map(|plant| plant.biomass.max(0.0))
        .sum();
    let total = flowers_biomass + grass_biomass;
    if total <= 0.0 {
        return (0, 0);
    }
    let clumps = (total * 18.0).ceil().clamp(3.0, 24.0) as usize;
    if flowers_biomass <= 0.0 {
        (0, clumps)
    } else if grass_biomass <= 0.0 {
        (clumps, 0)
    } else {
        let flowers = (clumps as f64 * flowers_biomass / total)
            .round()
            .clamp(1.0, (clumps - 1) as f64) as usize;
        (flowers, clumps - flowers)
    }
}

fn patch_offset(tile: &TileSnapshot, index: usize, count: usize, salt: u32) -> Vec3 {
    let phase = stable_phase(&tile.id, tile.q, tile.r, salt);
    let fraction = (index as f32 + 0.5) / count.max(1) as f32;
    let radius = 3.35 * fraction.sqrt();
    let angle = phase + index as f32 * 2.399_963_1;
    Vec3::new(radius * angle.cos(), 0.035, radius * angle.sin())
}

fn spawn_tile_water(
    commands: &mut Commands,
    assets: &AssetServer,
    parent: Entity,
    tile: &TileSnapshot,
) {
    let standing_water = tile.standing_water;
    let wet_biome =
        tile.biome.to_lowercase().contains("water") || tile.biome.to_lowercase().contains("pond");
    if standing_water < 0.08 && !wet_biome {
        return;
    }
    let scale = (1.5 + standing_water.min(1.0) * 2.0) as f32;
    let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(asset_for("pond")));
    commands.spawn((
        WorldAssetRoot(scene.clone()),
        Transform::from_xyz(0.7, 0.018, -0.65).with_scale(Vec3::splat(scale)),
        LandscapeWater {
            phase: stable_phase(&tile.id, tile.q, tile.r, 19),
            base_y: 0.018,
            base_scale: scale,
        },
        HabitatAsset(scene),
        ChildOf(parent),
        RenderLayers::layer(TERRAIN_LAYERS),
    ));
}

#[allow(clippy::type_complexity)]
fn animate_landscape(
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

fn sync_fauna_animation_controls(
    view: Res<LandscapeView>,
    mut players: Query<(&mut AnimationPlayer, &ActiveLandscapeAnimation)>,
) {
    let motion_scale = if view.reduced_motion { 0.25 } else { 1.0 };
    let speed = view.speed.max(1) as f32 * motion_scale;
    for (mut player, active) in &mut players {
        let Some(animation) = player.animation_mut(active.0) else {
            continue;
        };
        animation.set_speed(speed);
        if view.paused {
            animation.pause();
        } else {
            animation.resume();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn landscape_camera_controls(
    time: Res<Time>,
    view: Res<LandscapeView>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    mut motion: MessageReader<MouseMotion>,
    mut camera_requests: MessageReader<LandscapeCameraRequest>,
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_surfaces: Query<&RelativeCursorPosition, With<UiSurface>>,
    mut camera: Single<&mut Transform, With<LandscapeCamera>>,
    mut ground_backdrop: Query<
        &mut Transform,
        (With<LandscapeGroundBackdrop>, Without<LandscapeCamera>),
    >,
    mut state: ResMut<LandscapeCameraState>,
    mut report: ResMut<LandscapeCameraReport>,
) {
    let window = windows.single().ok();
    if !state.overview_fitted && !view.tiles.is_empty() {
        reset_overview(&mut state, &view, window);
    }
    let viewport_size = window.map_or(Vec2::ZERO, |window| {
        Vec2::new(window.width(), window.height())
    });
    if state.in_overview && state.overview_fitted && viewport_size != state.viewport_size {
        reset_overview(&mut state, &view, window);
    }
    for request in camera_requests.read() {
        apply_camera_request(&mut state, &view, *request, window);
    }
    if keys.just_pressed(KeyCode::Home) {
        apply_camera_request(&mut state, &view, LandscapeCameraRequest::Overview, window);
    }
    if keys.just_pressed(KeyCode::End) {
        apply_camera_request(
            &mut state,
            &view,
            LandscapeCameraRequest::FocusSelected,
            window,
        );
    }
    let dt = time.delta_secs();
    let forward = Vec3::new(-state.yaw.sin(), 0.0, -state.yaw.cos());
    let right = Vec3::new(state.yaw.cos(), 0.0, -state.yaw.sin());
    let pan_speed = state.distance * 0.52 * dt;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        state.target += forward * pan_speed;
        state.in_overview = false;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        state.target -= forward * pan_speed;
        state.in_overview = false;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        state.target -= right * pan_speed;
        state.in_overview = false;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        state.target += right * pan_speed;
        state.in_overview = false;
    }
    if keys.pressed(KeyCode::KeyQ) {
        state.yaw -= dt * 0.7;
        state.in_overview = false;
    }
    if keys.pressed(KeyCode::KeyE) {
        state.yaw += dt * 0.7;
        state.in_overview = false;
    }
    let cursor = window.and_then(Window::cursor_position);
    let over_ui = cursor.is_some_and(|position| {
        position.x < WORKBENCH_SIDEBAR_WIDTH
            || ui_surfaces.iter().any(RelativeCursorPosition::cursor_over)
    });
    if !over_ui {
        for event in wheel.read() {
            let sensitivity = match event.unit {
                bevy::input::mouse::MouseScrollUnit::Line => 0.12,
                bevy::input::mouse::MouseScrollUnit::Pixel => 0.001,
            };
            state.distance = (state.distance * (-event.y * sensitivity).exp())
                .clamp(CAMERA_MIN_DISTANCE, state.max_distance);
            state.in_overview = false;
        }
    } else {
        wheel.clear();
    }
    if state.drag_mode.is_none() && !over_ui {
        if buttons.just_pressed(MouseButton::Middle) {
            state.drag_button = Some(MouseButton::Middle);
            state.drag_mode = Some(
                if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
                    CameraDragMode::Pan
                } else {
                    CameraDragMode::Orbit
                },
            );
        } else if buttons.just_pressed(MouseButton::Right) {
            state.drag_button = Some(MouseButton::Right);
            state.drag_mode = Some(CameraDragMode::Pan);
        }
    }
    let drag_button_down = camera_drag_button_down(state.drag_button, &buttons);
    if let Some(mode) = state.drag_mode.filter(|_| drag_button_down) {
        for event in motion.read() {
            match mode {
                CameraDragMode::Orbit => {
                    (state.yaw, state.pitch) =
                        apply_orbit_drag(state.yaw, state.pitch, event.delta);
                }
                CameraDragMode::Pan => {
                    let scale = state.distance * CAMERA_FOV.tan() / viewport_size.y.max(1.0);
                    state.target -= right * event.delta.x * scale;
                    state.target += forward * event.delta.y * scale;
                }
            }
            state.in_overview = false;
        }
    } else {
        if !drag_button_down {
            state.drag_mode = None;
            state.drag_button = None;
        }
        motion.clear();
    }
    state.pitch = state.pitch.clamp(CAMERA_MIN_PITCH, CAMERA_MAX_PITCH);
    state.distance = state
        .distance
        .clamp(CAMERA_MIN_DISTANCE, state.max_distance);
    let blend = camera_smoothing_blend(dt, view.reduced_motion);
    state.rendered_target = state.rendered_target.lerp(state.target, blend);
    state.rendered_distance += (state.distance - state.rendered_distance) * blend;
    state.rendered_yaw += shortest_angle_delta(state.rendered_yaw, state.yaw) * blend;
    state.rendered_pitch += (state.pitch - state.rendered_pitch) * blend;
    let horizontal = state.rendered_distance * state.rendered_pitch.cos();
    let vertical = state.rendered_distance * state.rendered_pitch.sin();
    let offset = Vec3::new(
        state.rendered_yaw.sin() * horizontal,
        vertical,
        state.rendered_yaw.cos() * horizontal,
    );
    camera.translation = state.rendered_target + offset;
    camera.look_at(state.rendered_target, Vec3::Y);
    if let Ok(mut transform) = ground_backdrop.single_mut() {
        transform.translation.x = state.rendered_target.x;
        transform.translation.z = state.rendered_target.z;
    }
    report.target = state.rendered_target.to_array();
    report.distance = state.rendered_distance;
    report.yaw_radians = state.rendered_yaw;
    report.pitch_radians = state.rendered_pitch;
    report.dragging = state.drag_mode.is_some();
    report.drag_mode = state.drag_mode;
}

fn shortest_angle_delta(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn apply_orbit_drag(yaw: f32, pitch: f32, delta: Vec2) -> (f32, f32) {
    (
        yaw - delta.x * 0.0045,
        (pitch + delta.y * 0.004).clamp(CAMERA_MIN_PITCH, CAMERA_MAX_PITCH),
    )
}

fn camera_smoothing_blend(delta_seconds: f32, reduced_motion: bool) -> f32 {
    if reduced_motion || delta_seconds <= 0.0 {
        1.0
    } else {
        1.0 - (-delta_seconds / CAMERA_SMOOTHING_SECONDS).exp()
    }
}

fn apply_camera_request(
    state: &mut LandscapeCameraState,
    view: &LandscapeView,
    request: LandscapeCameraRequest,
    window: Option<&Window>,
) {
    match request {
        LandscapeCameraRequest::Overview => reset_overview(state, view, window),
        LandscapeCameraRequest::FocusSelected => {
            focus_selected(state, view, window);
            state.in_overview = false;
        }
    }
}

fn reset_overview(state: &mut LandscapeCameraState, view: &LandscapeView, window: Option<&Window>) {
    let (center, half_x, half_z) = if view.tiles.is_empty() {
        (Vec3::ZERO, 35.0, 35.0)
    } else {
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_z = f32::INFINITY;
        let mut max_z = f32::NEG_INFINITY;
        let mut center_y = 0.0;
        for tile in &view.tiles {
            let point = tile_world_center(tile);
            min_x = min_x.min(point.x);
            max_x = max_x.max(point.x);
            min_z = min_z.min(point.z);
            max_z = max_z.max(point.z);
            center_y += point.y;
        }
        center_y /= view.tiles.len() as f32;
        (
            Vec3::new((min_x + max_x) * 0.5, center_y, (min_z + max_z) * 0.5),
            (max_x - min_x) * 0.5 + HEX_RADIUS,
            (max_z - min_z) * 0.5 + HEX_RADIUS,
        )
    };
    state.yaw = -0.35;
    state.pitch = 0.88;
    let window_width = window.map_or(1280.0, Window::width).max(1.0);
    let window_height = window.map_or(800.0, Window::height).max(1.0);
    let available_aspect = ((window_width - WORKBENCH_SIDEBAR_WIDTH).max(window_width * 0.55)
        / window_height)
        .max(0.5);
    let tan_half_fov = (CAMERA_FOV * 0.5).tan();
    let margin = 0.82;
    let projected_half_width = half_x * state.yaw.cos().abs() + half_z * state.yaw.sin().abs();
    let projected_half_height = (half_x * state.yaw.sin().abs() + half_z * state.yaw.cos().abs())
        * state.pitch.sin()
        + 5.8 * state.pitch.cos();
    let fit_height = projected_half_height / (tan_half_fov * margin);
    let fit_width = projected_half_width / (tan_half_fov * available_aspect * margin);
    state.distance = fit_height.max(fit_width).max(48.0).max(CAMERA_MIN_DISTANCE);
    state.max_distance = (state.distance * 1.8).clamp(CAMERA_MAX_DISTANCE, 900.0);
    let screen_right = Vec3::new(state.yaw.cos(), 0.0, -state.yaw.sin());
    let sidebar_shift = WORKBENCH_SIDEBAR_WIDTH * state.distance * tan_half_fov / window_height;
    state.target = center - screen_right * sidebar_shift;
    state.viewport_size = Vec2::new(window_width, window_height);
    state.overview_fitted = true;
    state.in_overview = true;
}

fn focus_selected(state: &mut LandscapeCameraState, view: &LandscapeView, window: Option<&Window>) {
    let Some(selected_id) = view.selected_tile.as_deref() else {
        return;
    };
    let Some(tile) = view.tiles.iter().find(|tile| tile.id == selected_id) else {
        return;
    };
    let center = tile_world_center(tile);
    let right = Vec3::new(state.yaw.cos(), 0.0, -state.yaw.sin());
    state.distance = 26.0;
    let window_height = window.map_or(800.0, Window::height).max(1.0);
    let tan_half_fov = (CAMERA_FOV * 0.5).tan();
    let sidebar_shift = WORKBENCH_SIDEBAR_WIDTH * state.distance * tan_half_fov / window_height;
    state.target = center - right * sidebar_shift;
    state.pitch = state.pitch.clamp(CAMERA_MIN_PITCH, CAMERA_MAX_PITCH);
    state.overview_fitted = true;
}

#[allow(clippy::too_many_arguments)]
fn pick_landscape_tile(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_surfaces: Query<&RelativeCursorPosition, With<UiSurface>>,
    camera: Single<(&Camera, &GlobalTransform), With<LandscapeCamera>>,
    view: Res<LandscapeView>,
    state: Res<LandscapeCameraState>,
    mut picked: MessageWriter<LandscapeTilePicked>,
) {
    if !buttons.just_pressed(MouseButton::Left)
        || camera_gesture_blocks_pick(&buttons, &keys, state.drag_mode)
    {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    if cursor.x < 235.0 || ui_surfaces.iter().any(RelativeCursorPosition::cursor_over) {
        return;
    }
    let (camera, transform) = *camera;
    let Ok(ray) = camera.viewport_to_world(transform, cursor) else {
        return;
    };
    if let Some((tile_id, _point)) = ray_to_landscape(ray, &view.tiles) {
        picked.write(LandscapeTilePicked { tile_id });
    }
}

fn camera_gesture_blocks_pick(
    buttons: &ButtonInput<MouseButton>,
    keys: &ButtonInput<KeyCode>,
    drag_mode: Option<CameraDragMode>,
) -> bool {
    drag_mode.is_some()
        || buttons.pressed(MouseButton::Middle)
        || buttons.pressed(MouseButton::Right)
        || keys.pressed(KeyCode::ShiftLeft)
        || keys.pressed(KeyCode::ShiftRight)
}

fn camera_drag_button_down(
    drag_button: Option<MouseButton>,
    buttons: &ButtonInput<MouseButton>,
) -> bool {
    drag_button.is_some_and(|button| buttons.pressed(button))
}

fn asset_for(kind: &str) -> &'static str {
    match kind {
        "broadleaf" | "oak" => "landscape/oak.glb",
        "birch" => "landscape/birch.glb",
        "conifer" => "landscape/conifer.glb",
        "willow" => "landscape/willow.glb",
        "pond" => "landscape/pond.glb",
        "bush" => "landscape/shrub.glb",
        "reeds" => "landscape/reeds.glb",
        "rock" => "landscape/rocks.glb",
        "dead_tree" => "landscape/dead_tree.glb",
        "log" => "landscape/log.glb",
        "mushrooms" => "landscape/mushrooms.glb",
        "nestbox" => "landscape/nest_box.glb",
        "flowers" => "landscape/flowers.glb",
        _ => "landscape/grass.glb",
    }
}

fn fauna_asset(group: &str, species_id: &str) -> Option<&'static str> {
    match group {
        "bee" | "bumblebee" | "hoverfly" => Some("landscape/bee.glb"),
        "butterfly" | "moth" => Some("landscape/butterfly.glb"),
        "waterfowl" | "duck" => Some("landscape/duck.glb"),
        "beaver" => Some("landscape/beaver.glb"),
        "mammal" if species_id.contains("beaver") => Some("landscape/beaver.glb"),
        "bird" => Some("landscape/bird.glb"),
        _ => None,
    }
}

fn fauna_scale(group: &str) -> f32 {
    match group {
        "bee" | "bumblebee" | "hoverfly" | "butterfly" | "moth" => 0.88,
        "bird" => 0.95,
        "waterfowl" | "duck" => 1.0,
        _ => 0.9,
    }
}

fn representative_count(abundance: f64) -> usize {
    if abundance < 0.2 {
        1
    } else if abundance < 3.0 {
        2
    } else if abundance < 12.0 {
        3
    } else {
        4
    }
}

/// Convert odd-row snapshot coordinates to the XZ plane used by the renderer.
fn axial_to_world(q: i32, r: i32) -> (f32, f32) {
    (
        HEX_RADIUS * SQRT_3 * (q as f32 + r as f32 * 0.5),
        HEX_RADIUS * 1.5 * r as f32,
    )
}

/// Return the rendered 3D terrain center for an ecological snapshot tile.
pub fn tile_world_center(tile: &TileSnapshot) -> Vec3 {
    let (x, z) = axial_to_world(tile.q, tile.r);
    Vec3::new(x, tile_height(tile), z)
}

/// Cast against the exact fan mesh used to draw terrain, including elevation.
fn ray_to_landscape(ray: Ray3d, tiles: &[TileSnapshot]) -> Option<(String, Vec3)> {
    let direction = *ray.direction;
    let mut nearest: Option<(f32, &TileSnapshot)> = None;
    for tile in tiles {
        let (center, ring) = terrain_surface_vertices(tile, tiles);
        for index in 0..ring.len() {
            let next = (index + 1) % ring.len();
            let Some(distance) =
                ray_triangle_intersection(ray.origin, direction, center, ring[next], ring[index])
            else {
                continue;
            };
            if nearest.is_none_or(|(nearest_distance, _)| distance < nearest_distance) {
                nearest = Some((distance, tile));
            }
        }
    }
    nearest.map(|(distance, tile)| (tile.id.clone(), ray.get_point(distance)))
}

fn ray_triangle_intersection(
    origin: Vec3,
    direction: Vec3,
    a: Vec3,
    b: Vec3,
    c: Vec3,
) -> Option<f32> {
    let edge1 = b - a;
    let edge2 = c - a;
    let cross = direction.cross(edge2);
    let determinant = edge1.dot(cross);
    if determinant.abs() < 1e-7 {
        return None;
    }
    let inverse = determinant.recip();
    let offset = origin - a;
    let u = offset.dot(cross) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let second_cross = offset.cross(edge1);
    let v = direction.dot(second_cross) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let distance = edge2.dot(second_cross) * inverse;
    (distance >= 0.0).then_some(distance)
}

fn terrain_hex_mesh(tile: &TileSnapshot, all: &[TileSnapshot], overlay: LandscapeOverlay) -> Mesh {
    let (center_world, ring_world) = terrain_surface_vertices(tile, all);
    let mut positions = vec![[0.0, 0.0, 0.0]];
    let mut normals = vec![[0.0, 1.0, 0.0]];
    let mut uvs = vec![[0.5, 0.5]];
    let mut colors = vec![rgba(overlay_color(tile, overlay))];
    for (index, point) in ring_world.iter().enumerate() {
        let local = *point - center_world;
        positions.push([local.x, local.y, local.z]);
        normals.push([0.0, 1.0, 0.0]);
        uvs.push([
            0.5 + local.x / (HEX_RADIUS * 2.0),
            0.5 + local.z / (HEX_RADIUS * 2.0),
        ]);
        let noise = hash_noise(tile.q * 61 + index as i32, tile.r * 47 + index as i32);
        colors.push(rgba(
            overlay_color(tile, overlay).mix(&Color::srgb(0.39, 0.39, 0.26), noise * 0.12),
        ));
    }
    let mut indices = Vec::new();
    let ring_count = positions.len() - 1;
    for i in 0..ring_count {
        let next = (i + 1) % ring_count;
        indices.extend_from_slice(&[0, (next + 1) as u32, (i + 1) as u32]);
    }
    // Adjacent centers gently vary with ecological condition. Shared edges
    // are visually softened by broad transitions and the vegetation layer.
    mesh_from_attributes(positions, normals, uvs, colors, indices)
}

fn terrain_surface_vertices(tile: &TileSnapshot, all: &[TileSnapshot]) -> (Vec3, Vec<Vec3>) {
    let center = tile_world_center(tile);
    let x = center.x;
    let z = center.z;
    let corners: Vec<Vec3> = (0..6)
        .map(|index| {
            let angle = std::f32::consts::PI / 6.0 + index as f32 * std::f32::consts::TAU / 6.0;
            Vec3::new(
                x + angle.cos() * HEX_RADIUS,
                0.0,
                z + angle.sin() * HEX_RADIUS,
            )
        })
        .collect();
    let mut ring = Vec::with_capacity(6 * TERRAIN_EDGE_SUBDIVISIONS);
    for edge in 0..6 {
        let a = corners[edge];
        let b = corners[(edge + 1) % 6];
        for step in 0..TERRAIN_EDGE_SUBDIVISIONS {
            let point = a.lerp(b, step as f32 / TERRAIN_EDGE_SUBDIVISIONS as f32);
            ring.push(Vec3::new(
                point.x,
                smooth_ground_height((x, z), point.x - x, point.z - z, tile, all),
                point.z,
            ));
        }
    }
    (center, ring)
}

fn hex_ring_mesh(radius: f32, width: f32) -> Mesh {
    let mut positions = Vec::with_capacity(24);
    let mut normals = Vec::with_capacity(24);
    let mut uvs = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for i in 0..6 {
        let angle = std::f32::consts::PI / 6.0 + i as f32 * std::f32::consts::TAU / 6.0;
        for r in [radius - width, radius] {
            positions.push([angle.cos() * r, 0.0, angle.sin() * r]);
            normals.push([0.0, 1.0, 0.0]);
            uvs.push([i as f32 / 6.0, if r < radius { 0.0 } else { 1.0 }]);
        }
    }
    for i in 0..6 {
        let a = (i * 2) as u32;
        let b = ((i * 2 + 1) % 12) as u32;
        let c = ((i * 2 + 2) % 12) as u32;
        let d = ((i * 2 + 3) % 12) as u32;
        indices.extend_from_slice(&[a, c, b, b, c, d]);
    }
    mesh_from_attributes(
        positions,
        normals,
        uvs,
        vec![rgba(Color::WHITE); 12],
        indices,
    )
}

fn plane_mesh(width: f32, depth: f32) -> Mesh {
    let x = width / 2.0;
    let z = depth / 2.0;
    mesh_from_attributes(
        vec![[-x, 0.0, -z], [x, 0.0, -z], [x, 0.0, z], [-x, 0.0, z]],
        vec![[0.0, 1.0, 0.0]; 4],
        vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]],
        vec![rgba(Color::WHITE); 4],
        vec![0, 2, 1, 0, 3, 2],
    )
}

fn mesh_from_attributes(
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh.compute_normals();
    mesh
}

fn overlay_color(tile: &TileSnapshot, overlay: LandscapeOverlay) -> Color {
    let (low, high, amount) = match overlay {
        LandscapeOverlay::Habitat => (
            Color::srgb(0.27, 0.27, 0.20),
            Color::srgb(0.31, 0.49, 0.25),
            tile.vitality,
        ),
        LandscapeOverlay::Vitality => (
            Color::srgb(0.47, 0.29, 0.20),
            Color::srgb(0.28, 0.55, 0.29),
            tile.vitality,
        ),
        LandscapeOverlay::Moisture => (
            Color::srgb(0.66, 0.55, 0.33),
            Color::srgb(0.13, 0.43, 0.56),
            tile.moisture,
        ),
        LandscapeOverlay::Pollution => (
            Color::srgb(0.28, 0.47, 0.30),
            Color::srgb(0.63, 0.30, 0.19),
            tile.pollution,
        ),
    };
    low.mix(&high, amount.clamp(0.0, 1.0) as f32)
}

fn tile_height(tile: &TileSnapshot) -> f32 {
    ((tile.elevation as f32 - 0.48) * 2.8
        + (tile.vitality as f32 - 0.5) * 0.11
        + tile.standing_water as f32 * 0.06)
        .clamp(-0.32, 0.34)
}

fn smooth_ground_height(
    center: (f32, f32),
    local_x: f32,
    local_z: f32,
    tile: &TileSnapshot,
    all: &[TileSnapshot],
) -> f32 {
    let world_x = center.0 + local_x;
    let world_z = center.1 + local_z;
    let mut weighted = 0.0;
    let mut total = 0.0;
    for candidate in all {
        let (x, z) = axial_to_world(candidate.q, candidate.r);
        let distance = Vec2::new(world_x - x, world_z - z).length();
        let weight = (1.0 - distance / (HEX_RADIUS * 1.75)).max(0.0).powi(2);
        weighted += tile_height(candidate) * weight;
        total += weight;
    }
    let interpolated = if total > 0.0 {
        weighted / total
    } else {
        tile_height(tile)
    };
    let rolling = (world_x * 0.12).sin() * (world_z * 0.15).cos() * 0.035;
    interpolated + rolling
}

fn terrain_signature(tile: &TileSnapshot, all: &[TileSnapshot], overlay: LandscapeOverlay) -> u64 {
    let mut hash = stable_phase(&tile.id, tile.q, tile.r, overlay as u32).to_bits() as u64;
    for candidate in all {
        let height_bucket = (tile_height(candidate) * 20.0).round() as i32 as u64;
        hash = hash.rotate_left(7) ^ height_bucket;
    }
    let overlay_value = match overlay {
        LandscapeOverlay::Habitat | LandscapeOverlay::Vitality => tile.vitality,
        LandscapeOverlay::Moisture => tile.moisture,
        LandscapeOverlay::Pollution => tile.pollution,
    };
    hash ^ (overlay as u64) ^ (overlay_value * 20.0).round() as u64
}

fn habitat_signature(tile: &TileSnapshot) -> u64 {
    let wetland = tile.standing_water > 0.12 || tile.biome.to_lowercase().contains("marsh");
    let tree = tile
        .plants
        .iter()
        .filter(|plant| plant.color_category == "tree" || plant.canopy_layer == "canopy")
        .max_by(|left, right| left.height.total_cmp(&right.height));
    let tree_kind = tree.map_or(0, |plant| match tree_asset_for_species(&plant.species_id) {
        "willow" => 1u64,
        "oak" => 2,
        "conifer" => 3,
        _ => 4,
    });
    let tree_height_bucket = tree
        .map(|plant| (plant.height * 16.0).round().clamp(0.0, 15.0) as u64)
        .unwrap_or(0);
    let shrub_count = tile
        .plants
        .iter()
        .filter(|plant| plant.color_category == "shrub")
        .count()
        .min(3) as u64;
    let (flower_clumps, grass_clumps) = ground_clump_counts(tile);
    u64::from(wetland)
        | (tree_kind << 1)
        | (tree_height_bucket << 4)
        | (shrub_count << 8)
        | ((flower_clumps as u64) << 10)
        | ((grass_clumps as u64) << 15)
        | (u64::from(wetland && tile.standing_water > 0.08) << 20)
        | (u64::from(tile.nest_box) << 21)
        | (u64::from(tree.is_none() && tile.deadwood > 0.25) << 22)
        | (u64::from(tile.deadwood > 0.25 && (tile.q + tile.r).rem_euclid(2) == 0) << 23)
        | (u64::from(tile.fungi.iter().any(|fungus| fungus.fruiting)) << 24)
}

fn hash_noise(x: i32, y: i32) -> f32 {
    let mut value = (x as u32).wrapping_mul(0x9E37_79B9) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    (value as f32 / u32::MAX as f32).clamp(0.0, 1.0)
}

fn stable_phase(id: &str, q: i32, r: i32, salt: u32) -> f32 {
    let mut hash = 2_166_136_261u32 ^ salt;
    for byte in id.bytes() {
        hash = (hash ^ byte as u32).wrapping_mul(16_777_619);
    }
    hash ^= q as u32;
    hash = hash.wrapping_mul(16_777_619) ^ r as u32;
    (hash as f32 / u32::MAX as f32) * std::f32::consts::TAU
}

fn rgba(color: Color) -> [f32; 4] {
    let value = color.to_linear();
    [value.red, value.green, value.blue, value.alpha]
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::MinimalPlugins;
    use bevy::asset::AssetApp;
    use bevy::math::Dir3;
    use ecosim_restoration::Session;

    #[test]
    fn orbit_drag_rotates_and_keeps_pitch_above_ground_clamp() {
        let mut yaw = -0.35;
        let mut pitch = 0.88;

        (yaw, pitch) = apply_orbit_drag(yaw, pitch, Vec2::new(40.0, 20.0));
        assert!((yaw + 0.53).abs() < 0.0001);
        assert!((pitch - 0.96).abs() < 0.0001);

        let (_, clamped_pitch) = apply_orbit_drag(yaw, pitch, Vec2::new(0.0, 10_000.0));
        assert_eq!(clamped_pitch, CAMERA_MAX_PITCH);
    }

    #[test]
    fn camera_smoothing_has_the_same_time_response_at_different_frame_rates() {
        let blend_30fps = camera_smoothing_blend(1.0 / 30.0, false);
        let blend_60fps = camera_smoothing_blend(1.0 / 60.0, false);
        let remaining_30fps = (1.0 - blend_30fps).powi(30);
        let remaining_60fps = (1.0 - blend_60fps).powi(60);

        assert!((remaining_30fps - remaining_60fps).abs() < 0.0001);
        assert_eq!(camera_smoothing_blend(1.0 / 60.0, true), 1.0);
    }

    #[test]
    fn camera_gestures_and_shift_click_do_not_pick_tiles() {
        let mut buttons = ButtonInput::<MouseButton>::default();
        let keys = ButtonInput::<KeyCode>::default();
        buttons.press(MouseButton::Middle);
        assert!(camera_gesture_blocks_pick(
            &buttons,
            &keys,
            Some(CameraDragMode::Orbit)
        ));

        buttons.release(MouseButton::Middle);
        let mut keys = keys;
        keys.press(KeyCode::ShiftLeft);
        assert!(camera_gesture_blocks_pick(&buttons, &keys, None));
        assert!(!camera_gesture_blocks_pick(
            &buttons,
            &ButtonInput::default(),
            None
        ));
    }

    #[test]
    fn shift_middle_drag_keeps_pan_gesture_captured() {
        let mut buttons = ButtonInput::<MouseButton>::default();
        let mut keys = ButtonInput::<KeyCode>::default();
        buttons.press(MouseButton::Middle);
        keys.press(KeyCode::ShiftLeft);

        assert!(camera_drag_button_down(Some(MouseButton::Middle), &buttons));
        keys.release(KeyCode::ShiftLeft);
        assert!(camera_drag_button_down(Some(MouseButton::Middle), &buttons));
    }

    #[test]
    fn camera_control_queries_validate_without_a_renderer_or_gpu() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<LandscapeView>()
            .init_resource::<LandscapeCameraState>()
            .init_resource::<LandscapeCameraReport>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<MouseWheel>()
            .add_message::<MouseMotion>()
            .add_message::<LandscapeCameraRequest>()
            .add_systems(Update, landscape_camera_controls);

        app.update();
    }

    #[test]
    fn elevated_hex_ray_pick_hits_its_rendered_surface() {
        let mut tiles = Session::new().unwrap().snapshot();
        let target = tiles
            .iter_mut()
            .find(|tile| tile.q == 0 && tile.r == 0)
            .unwrap();
        target.elevation = 0.95;
        target.vitality = 0.9;
        let tile_id = target.id.clone();
        let expected_height = tile_height(target);
        let (x, z) = axial_to_world(target.q, target.r);
        let ray = Ray3d::new(Vec3::new(x, 10.0, z), Dir3::NEG_Y);

        let (hit_id, hit_point) = ray_to_landscape(ray, &tiles).unwrap();

        assert_eq!(hit_id, tile_id);
        assert!(hit_point.y > 0.25);
        assert!((hit_point.y - expected_height).abs() < 0.0001);
    }

    #[test]
    fn animation_queries_validate_without_a_renderer_or_gpu() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<LandscapeView>()
            .init_resource::<FaunaMotionClock>()
            .add_systems(Update, animate_landscape);

        app.update();
    }

    #[test]
    fn landscape_projection_queries_validate_with_empty_world_data() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_resource::<LandscapeView>()
            .init_resource::<FaunaAnimations>()
            .insert_resource(LandscapeMaterials {
                ground: Handle::default(),
                selected: Handle::default(),
            })
            .add_systems(Update, sync_landscape);

        app.update();
    }
}
