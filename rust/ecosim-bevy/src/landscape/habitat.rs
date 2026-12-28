//! Plants, water and props on a hex, chosen from its ecological snapshot.

use super::terrain::stable_phase;
use bevy::prelude::*;
use bevy::world_serialization::WorldAsset;
use ecosim_restoration::TileSnapshot;

#[derive(Component)]
pub(super) struct LandscapeWater {
    pub(super) phase: f32,
    pub(super) base_y: f32,
    pub(super) base_scale: f32,
}

#[derive(Component)]
pub(super) struct WindSway {
    pub(super) phase: f32,
    pub(super) amount: f32,
}

#[derive(Component)]
pub(super) struct HabitatAsset(pub(super) Handle<WorldAsset>);

pub(super) fn spawn_tile_habitat(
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
        ));
        if let Some(wind) = wind_component {
            entity.insert(wind);
        }
    }
}

pub(super) fn tree_asset_for_species(species_id: &str) -> &'static str {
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

pub(super) fn ground_clump_counts(tile: &TileSnapshot) -> (usize, usize) {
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

pub(super) fn patch_offset(tile: &TileSnapshot, index: usize, count: usize, salt: u32) -> Vec3 {
    let phase = stable_phase(&tile.id, tile.q, tile.r, salt);
    let fraction = (index as f32 + 0.5) / count.max(1) as f32;
    let radius = 3.35 * fraction.sqrt();
    let angle = phase + index as f32 * 2.399_963_1;
    Vec3::new(radius * angle.cos(), 0.035, radius * angle.sin())
}

pub(super) fn has_open_water(tile: &TileSnapshot) -> bool {
    let biome = tile.biome.to_lowercase();
    tile.standing_water >= 0.08 || biome.contains("water") || biome.contains("pond")
}

pub(super) fn spawn_tile_water(
    commands: &mut Commands,
    assets: &AssetServer,
    parent: Entity,
    tile: &TileSnapshot,
) {
    if !has_open_water(tile) {
        return;
    }
    let standing_water = tile.standing_water;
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
    ));
}

pub(super) fn asset_for(kind: &str) -> &'static str {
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

pub(super) fn habitat_signature(tile: &TileSnapshot) -> u64 {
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
