//! Setting up the scene and keeping it in step with the simulation snapshots.

use super::camera::{CAMERA_FOV, LandscapeCamera, LandscapeGroundBackdrop};
use super::fauna::{
    FaunaAnimations, WildlifeVisual, animation_for_fauna, fauna_asset, fauna_scale,
    representative_count,
};
use super::habitat::{
    HabitatAsset, LandscapeWater, habitat_signature, spawn_tile_habitat, spawn_tile_water,
};
use super::particles::{Particle, ParticleLook, spawn_tile_particles};
use super::sky::daylight_camera;
use super::surfaces::ground_material;
use super::terrain::{
    axial_to_world, plane_mesh, selection_outline_mesh, stable_phase, terrain_hex_mesh,
    terrain_signature, tile_height, tile_world_center,
};
use super::{LandscapeOverlay, LandscapeView};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::BTreeMap;

#[derive(Component)]
pub(super) struct LandscapeTileVisual {
    pub(super) id: String,
    pub(super) terrain_signature: u64,
    pub(super) habitat_signature: u64,
    pub(super) mesh: Handle<Mesh>,
}

#[derive(Component)]
pub(super) struct LandscapeSelection;

#[derive(Resource)]
pub(super) struct LandscapeMaterials {
    pub(super) ground: Handle<StandardMaterial>,
    /// Plain ground for the data overlays, where only the colour should speak.
    pub(super) data: Handle<StandardMaterial>,
    pub(super) selected: Handle<StandardMaterial>,
}

pub(super) fn setup_landscape(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.insert_resource(LandscapeMaterials {
        ground: materials.add(ground_material(&mut images)),
        data: materials.add(StandardMaterial {
            perceptual_roughness: 1.0,
            reflectance: 0.1,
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
        Projection::Perspective(PerspectiveProjection {
            fov: CAMERA_FOV,
            near: 0.1,
            far: 1_000.0,
            ..default()
        }),
        daylight_camera(),
        Transform::from_xyz(0.0, 54.0, 54.0).looking_at(Vec3::ZERO, Vec3::Y),
        LandscapeCamera,
    ));
    let ground_mesh = meshes.add(plane_mesh(5_000.0, 5_000.0));
    let ground_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.28, 0.16),
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    });
    commands.spawn((
        Mesh3d(ground_mesh),
        MeshMaterial3d(ground_material),
        Transform::from_xyz(0.0, -0.38, 0.0),
        LandscapeGroundBackdrop,
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn sync_landscape(
    mut commands: Commands,
    view: Res<LandscapeView>,
    assets: Res<AssetServer>,
    fauna_animations: Res<FaunaAnimations>,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Res<LandscapeMaterials>,
    particle_look: Res<ParticleLook>,
    mut tile_query: Query<
        (Entity, &mut LandscapeTileVisual, &mut Transform),
        With<LandscapeTileVisual>,
    >,
    habitat_roots: Query<
        (Entity, &ChildOf),
        Or<(With<HabitatAsset>, With<LandscapeWater>, With<Particle>)>,
    >,
    selection_query: Query<Entity, With<LandscapeSelection>>,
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

    let ground = if view.overlay == LandscapeOverlay::Habitat {
        &materials.ground
    } else {
        &materials.data
    };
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
                    commands
                        .entity(entity)
                        .insert(MeshMaterial3d(ground.clone()));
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
                spawn_tile_particles(&mut commands, &particle_look, entity, tile);
            }
            continue;
        }
        let center = tile_world_center(tile);
        let mesh = meshes.add(terrain_hex_mesh(tile, &view.tiles, view.overlay));
        let tile_entity = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(ground.clone()),
                Transform::from_translation(center),
                LandscapeTileVisual {
                    id: tile.id.clone(),
                    terrain_signature,
                    habitat_signature,
                    mesh,
                },
            ))
            .id();
        spawn_tile_habitat(&mut commands, &assets, tile_entity, tile);
        spawn_tile_water(&mut commands, &assets, tile_entity, tile);
        spawn_tile_particles(&mut commands, &particle_look, tile_entity, tile);
    }
    for entity in remaining.into_values() {
        commands.entity(entity).despawn();
    }

    let selected = view
        .selected_tile
        .as_ref()
        .and_then(|id| view.tiles.iter().find(|tile| tile.id == *id));
    if let Some(tile) = selected {
        let outline = Mesh3d(meshes.add(selection_outline_mesh(tile, &view.tiles)));
        let place = Transform::from_translation(tile_world_center(tile));
        if let Ok(entity) = selection_query.single() {
            commands.entity(entity).insert((outline, place));
        } else {
            commands.spawn((
                outline,
                place,
                MeshMaterial3d(materials.selected.clone()),
                LandscapeSelection,
                NotShadowCaster,
            ));
        }
    } else {
        for entity in &selection_query {
            commands.entity(entity).despawn();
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

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::MinimalPlugins;
    use bevy::asset::AssetApp;

    #[test]
    fn landscape_projection_queries_validate_with_empty_world_data() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_resource::<LandscapeView>()
            .init_resource::<FaunaAnimations>()
            .init_resource::<ParticleLook>()
            .insert_resource(LandscapeMaterials {
                ground: Handle::default(),
                data: Handle::default(),
                selected: Handle::default(),
            })
            .add_systems(Update, sync_landscape);

        app.update();
    }
}
