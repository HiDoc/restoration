//! The perspective camera: mouse, keyboard and overview framing.

use super::terrain::{HEX_RADIUS, tile_world_center};
use super::{LandscapeCameraRequest, LandscapeView};
use crate::app::UiSurface;
use bevy::input::mouse::MouseMotion;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;

pub(super) const WORKBENCH_SIDEBAR_WIDTH: f32 = 235.0;
pub(super) const CAMERA_FOV: f32 = 50.0_f32.to_radians();
pub(super) const CAMERA_MIN_DISTANCE: f32 = 8.0;
pub(super) const CAMERA_MAX_DISTANCE: f32 = 260.0;
pub(super) const CAMERA_MIN_PITCH: f32 = 20.0_f32.to_radians();
pub(super) const CAMERA_MAX_PITCH: f32 = 78.0_f32.to_radians();
pub(super) const CAMERA_SMOOTHING_SECONDS: f32 = 0.12;

#[derive(Component)]
pub(crate) struct LandscapeCamera;

#[derive(Component)]
pub(super) struct LandscapeGroundBackdrop;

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
pub(super) struct LandscapeCameraState {
    // Input and requests update the logical pose; the rendered pose eases toward it.
    pub(super) target: Vec3,
    pub(super) distance: f32,
    pub(super) max_distance: f32,
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    pub(super) rendered_target: Vec3,
    pub(super) rendered_distance: f32,
    pub(super) rendered_yaw: f32,
    pub(super) rendered_pitch: f32,
    pub(super) drag_mode: Option<CameraDragMode>,
    pub(super) drag_button: Option<MouseButton>,
    pub(super) overview_fitted: bool,
    pub(super) in_overview: bool,
    pub(super) viewport_size: Vec2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CameraDragMode {
    Orbit,
    Pan,
}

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

#[allow(clippy::too_many_arguments)]
pub(super) fn landscape_camera_controls(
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

pub(super) fn shortest_angle_delta(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

pub(super) fn apply_orbit_drag(yaw: f32, pitch: f32, delta: Vec2) -> (f32, f32) {
    (
        yaw - delta.x * 0.0045,
        (pitch + delta.y * 0.004).clamp(CAMERA_MIN_PITCH, CAMERA_MAX_PITCH),
    )
}

pub(super) fn camera_smoothing_blend(delta_seconds: f32, reduced_motion: bool) -> f32 {
    if reduced_motion || delta_seconds <= 0.0 {
        1.0
    } else {
        1.0 - (-delta_seconds / CAMERA_SMOOTHING_SECONDS).exp()
    }
}

pub(super) fn apply_camera_request(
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

pub(super) fn reset_overview(
    state: &mut LandscapeCameraState,
    view: &LandscapeView,
    window: Option<&Window>,
) {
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

pub(super) fn focus_selected(
    state: &mut LandscapeCameraState,
    view: &LandscapeView,
    window: Option<&Window>,
) {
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

pub(super) fn camera_drag_button_down(
    drag_button: Option<MouseButton>,
    buttons: &ButtonInput<MouseButton>,
) -> bool {
    drag_button.is_some_and(|button| buttons.pressed(button))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::MinimalPlugins;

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
}
