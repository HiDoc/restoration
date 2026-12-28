//! What the scene has loaded and shows, for captures and browser diagnostics.

use super::fauna::WildlifeVisual;
use super::habitat::HabitatAsset;
use super::scene::LandscapeTileVisual;
use bevy::asset::RecursiveDependencyLoadState;
use bevy::prelude::*;
use bevy::world_serialization::WorldAsset;
use std::collections::BTreeMap;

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

#[derive(Resource)]
pub(super) struct LandscapeModels(pub(super) Vec<(&'static str, Handle<WorldAsset>)>);

pub(super) fn load_landscape_asset_audit(mut commands: Commands, assets: Res<AssetServer>) {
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
pub(super) fn audit_landscape_assets(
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
