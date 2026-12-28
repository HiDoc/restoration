//! Which hex the pointer is over, from the raised terrain surface.

use super::camera::{CameraDragMode, LandscapeCamera, LandscapeCameraState};
use super::terrain::terrain_surface_vertices;
use super::{LandscapeTilePicked, LandscapeView};
use crate::app::UiSurface;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;
use ecosim_restoration::TileSnapshot;

#[allow(clippy::too_many_arguments)]
pub(super) fn pick_landscape_tile(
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

pub(super) fn camera_gesture_blocks_pick(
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

/// Cast against the exact fan mesh used to draw terrain, including elevation.
pub(super) fn ray_to_landscape(ray: Ray3d, tiles: &[TileSnapshot]) -> Option<(String, Vec3)> {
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

pub(super) fn ray_triangle_intersection(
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

#[cfg(test)]
mod tests {
    use super::super::terrain::axial_to_world;
    use super::super::terrain::tile_height;
    use super::super::terrain::{selection_outline_mesh, tile_world_center};
    use super::*;
    use bevy::math::Dir3;
    use ecosim_restoration::Session;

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
    fn the_selection_outline_lies_above_the_ground_all_the_way_round() {
        let tiles = Session::new().unwrap().snapshot();
        for tile in &tiles {
            let center = tile_world_center(tile);
            let outline = selection_outline_mesh(tile, &tiles);
            let positions = outline
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|values| values.as_float3())
                .unwrap();
            for position in positions {
                let point = center + Vec3::from(*position);
                let ray = Ray3d::new(Vec3::new(point.x, 10.0, point.z), Dir3::NEG_Y);
                let (_, ground) = ray_to_landscape(ray, &tiles).unwrap();
                assert!(point.y > ground.y, "{} is buried at {point}", tile.id);
            }
        }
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
}
