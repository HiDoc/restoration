//! Animals: their models, sizes and animation clips.

use super::LandscapeView;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

#[derive(Component)]
pub(super) struct WildlifeVisual {
    pub(super) species_id: String,
    pub(super) group: String,
    pub(super) q: i32,
    pub(super) r: i32,
    pub(super) representative: usize,
    pub(super) phase: f32,
    pub(super) base_height: f32,
    pub(super) height_offset: f32,
}

#[derive(Component, Clone)]
pub(super) struct AnimationToPlay {
    pub(super) graph: Handle<AnimationGraph>,
    pub(super) node: AnimationNodeIndex,
}

#[derive(Component)]
pub(super) struct ActiveLandscapeAnimation(pub(super) AnimationNodeIndex);

#[derive(Resource, Default)]
pub(super) struct FaunaAnimations {
    pub(super) bird: Option<AnimationToPlay>,
    pub(super) duck: Option<AnimationToPlay>,
    pub(super) beaver: Option<AnimationToPlay>,
    pub(super) bee: Option<AnimationToPlay>,
    pub(super) butterfly: Option<AnimationToPlay>,
}

pub(super) fn setup_fauna_animations(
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

pub(super) fn animation_for_fauna<'a>(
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

pub(super) fn start_landscape_animations(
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

pub(super) fn sync_fauna_animation_controls(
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

pub(super) fn fauna_asset(group: &str, species_id: &str) -> Option<&'static str> {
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

pub(super) fn fauna_scale(group: &str) -> f32 {
    match group {
        "bee" | "bumblebee" | "hoverfly" | "butterfly" | "moth" => 0.88,
        "bird" => 0.95,
        "waterfowl" | "duck" => 1.0,
        _ => 0.9,
    }
}

pub(super) fn representative_count(abundance: f64) -> usize {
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
