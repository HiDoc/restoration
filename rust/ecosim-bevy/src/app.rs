use bevy::window::PrimaryWindow;
use bevy::window::WindowResolution;
use bevy::{input::mouse::MouseWheel, prelude::*, ui::RelativeCursorPosition};
use ecosim_restoration::{Metrics, Session, TileSnapshot, Tool};

#[cfg(not(target_arch = "wasm32"))]
use crate::landscape::LandscapeCameraRequest;
use crate::landscape::{
    LandscapeAssetAudit, LandscapeCamera, LandscapeCameraReport, LandscapeOverlay, LandscapePlugin,
    LandscapeSystems, LandscapeTilePicked, LandscapeView, tile_world_center,
};
use crate::persistence;

const SIDEBAR_WIDTH: f32 = 235.0;
const PARCHMENT: Color = Color::srgb(0.933, 0.894, 0.800);
const PARCHMENT_DARK: Color = Color::srgb(0.83, 0.77, 0.64);
const INK: Color = Color::srgb(0.17, 0.13, 0.09);
const FOREST: Color = Color::srgb(0.078, 0.16, 0.11);
const FOREST_LIGHT: Color = Color::srgb(0.15, 0.27, 0.19);
const BRASS: Color = Color::srgb(0.79, 0.64, 0.15);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Overlay {
    Habitat,
    Vitality,
    Moisture,
    Pollution,
}

impl Overlay {
    const ALL: [Self; 4] = [
        Self::Habitat,
        Self::Vitality,
        Self::Moisture,
        Self::Pollution,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Habitat => "Habitat",
            Self::Vitality => "Vitality",
            Self::Moisture => "Moisture",
            Self::Pollution => "Pollution",
        }
    }

    fn legend(self) -> String {
        match self {
            Self::Habitat => "Habitat",
            Self::Vitality => "Vitality  0-100%",
            Self::Moisture => "Moisture  0-100%",
            Self::Pollution => "Pollution  0-100%",
        }
        .to_owned()
    }
}

#[derive(Resource, Default)]
pub(crate) struct SessionState {
    pub(crate) session: Option<Session>,
    pub(crate) selected_tile: Option<String>,
    pub(crate) message: Option<String>,
}

#[derive(Resource)]
pub(crate) struct RunControls {
    pub(crate) paused: bool,
    pub(crate) reduced_motion: bool,
    observing: bool,
    pub(crate) speed: u32,
    pub(crate) tool: Tool,
    overlay: Overlay,
}

impl Default for RunControls {
    fn default() -> Self {
        Self {
            paused: false,
            reduced_motion: false,
            observing: true,
            speed: 1,
            tool: Tool::NativePlanting,
            overlay: Overlay::Habitat,
        }
    }
}

#[derive(Resource, Default)]
struct LandscapeSceneReadiness {
    ready: bool,
    asset_error: bool,
}

#[derive(Component)]
pub(crate) struct UiSurface;

#[derive(Component)]
struct Sidebar;

#[derive(Component)]
enum HudLine {
    Metrics,
    Inspector,
    Toast,
    Legend,
    SiteStatus,
    Goal,
}

#[derive(Clone, Copy)]
enum WidgetAction {
    Inspect,
    Tool(Tool),
    Overlay(Overlay),
    TogglePause,
    Speed(u32),
    Save,
    Load,
    Step,
}

#[derive(Component)]
struct WidgetButton(WidgetAction);

#[cfg(not(target_arch = "wasm32"))]
#[derive(Resource, Default)]
struct CaptureState {
    path: Option<std::path::PathBuf>,
    detail: bool,
    started: Option<std::time::Instant>,
    ready_frames: u32,
    focus_requested: bool,
    request_sent: bool,
}

fn scene_screen_projections(
    tiles: &[TileSnapshot],
    audit: &LandscapeAssetAudit,
    camera: Option<(&Camera, &GlobalTransform)>,
    viewport_size: Vec2,
) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    let Some((camera, camera_transform)) = camera else {
        return (Vec::new(), Vec::new());
    };
    let project = |world_position| {
        camera
            .world_to_viewport(camera_transform, world_position)
            .ok()
            .filter(|point| {
                point.x >= 0.0
                    && point.y >= 0.0
                    && point.x <= viewport_size.x
                    && point.y <= viewport_size.y
            })
    };
    let tile_centers = tiles
        .iter()
        .filter_map(|tile| {
            let point = project(tile_world_center(tile))?;
            Some(serde_json::json!({
                "id": tile.id,
                "q": tile.q,
                "r": tile.r,
                "x": point.x,
                "y": point.y
            }))
        })
        .collect();
    let animals = audit
        .animal_world_positions
        .iter()
        .filter_map(|animal| {
            let point = project(Vec3::from_array(animal.world_position))?;
            Some(serde_json::json!({
                "speciesId": animal.species_id,
                "worldPosition": animal.world_position,
                "screenX": point.x,
                "screenY": point.y
            }))
        })
        .collect();
    (tile_centers, animals)
}

/// Start the cross-platform restoration game.
pub fn run() {
    run_with_capture(None);
}

pub fn run_with_capture(capture_path: Option<std::path::PathBuf>) {
    run_with_capture_options(capture_path, false);
}

pub fn run_with_capture_options(capture_path: Option<std::path::PathBuf>, detail: bool) {
    #[cfg(target_arch = "wasm32")]
    let _ = detail;
    let primary_window = Window {
        title: "EcoSim — Sanctuary Restoration".to_owned(),
        resolution: WindowResolution::new(1280, 800),
        resize_constraints: WindowResizeConstraints {
            min_width: 900.0,
            min_height: 600.0,
            ..default()
        },
        ..default()
    };
    #[cfg(target_arch = "wasm32")]
    let primary_window = {
        let mut window = primary_window;
        window.canvas = Some("#ecosim-canvas".to_owned());
        window.fit_canvas_to_parent = true;
        window
    };

    let mut app = App::new();
    #[cfg(not(target_arch = "wasm32"))]
    let asset_root = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|parent| parent.join("assets")))
        .filter(|path| path.join("landscape").is_dir())
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default().join("assets"));
    #[cfg(not(target_arch = "wasm32"))]
    let asset_file_path = asset_root.to_string_lossy().into_owned();
    #[cfg(target_arch = "wasm32")]
    let asset_file_path = "assets".to_owned();
    app.insert_resource(Time::<Fixed>::from_seconds(1.0))
        .insert_resource(ClearColor(FOREST))
        .init_resource::<SessionState>()
        .init_resource::<RunControls>()
        .init_resource::<LandscapeSceneReadiness>()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(primary_window),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: asset_file_path,
                    meta_check: bevy::asset::AssetMetaCheck::Never,
                    ..default()
                }),
        )
        .add_plugins(LandscapePlugin)
        .init_resource::<LandscapeView>()
        .add_systems(
            Startup,
            (restore_or_create_session, setup_workbench).chain(),
        )
        .add_systems(
            Update,
            (game_shortcuts, widget_actions).before(LandscapeSystems::Input),
        )
        .add_systems(
            Update,
            process_tile_picks
                .after(LandscapeSystems::Input)
                .before(LandscapeSystems::Project),
        )
        .add_systems(
            Update,
            sync_landscape_view
                .after(process_tile_picks)
                .before(LandscapeSystems::Project),
        )
        .add_systems(Update, sidebar_scroll)
        .add_systems(
            Update,
            update_landscape_readiness.after(LandscapeSystems::Animate),
        )
        .add_systems(Update, refresh_workbench.after(update_landscape_readiness))
        .add_systems(Update, style_buttons.after(LandscapeSystems::Project))
        .add_systems(FixedUpdate, advance_simulation);
    #[cfg(target_arch = "wasm32")]
    app.add_systems(Startup, restore_reduced_motion_preference);
    #[cfg(target_arch = "wasm32")]
    app.add_systems(
        Update,
        emit_browser_scene_report.after(LandscapeSystems::Animate),
    );

    #[cfg(not(target_arch = "wasm32"))]
    app.insert_resource(CaptureState {
        path: capture_path,
        detail,
        ..default()
    })
    .add_systems(Update, (capture_frame, finish_capture));
    #[cfg(target_arch = "wasm32")]
    let _ = capture_path;

    app.run();
}

#[cfg(not(target_arch = "wasm32"))]
fn capture_frame(
    mut capture: ResMut<CaptureState>,
    mut commands: Commands,
    mut exit: MessageWriter<bevy::app::AppExit>,
    audit: Res<LandscapeAssetAudit>,
    mut camera_requests: MessageWriter<LandscapeCameraRequest>,
) {
    let Some(path) = capture.path.clone() else {
        return;
    };
    let started = *capture.started.get_or_insert_with(std::time::Instant::now);
    if capture.request_sent {
        if started.elapsed() > std::time::Duration::from_secs(120) {
            eprintln!("Timed out writing screenshot {}", path.display());
            exit.write(bevy::app::AppExit::from_code(1));
        }
        return;
    }
    if started.elapsed() > std::time::Duration::from_secs(120) {
        eprintln!(
            "Timed out waiting for landscape assets before capture {}: loaded={}/{}, pending={}, failed={:?}, active animation players={}",
            path.display(),
            audit.loaded_model_files,
            audit.expected_model_files,
            audit.pending,
            audit.failed,
            audit.active_animation_players
        );
        exit.write(bevy::app::AppExit::from_code(1));
        return;
    }
    if audit.pending == 0 && !audit.failed.is_empty() {
        eprintln!(
            "Landscape assets failed before capture {}: {:?}",
            path.display(),
            audit.failed
        );
        exit.write(bevy::app::AppExit::from_code(1));
        return;
    }
    if audit.loaded_model_files != audit.expected_model_files
        || audit.expected_model_files != 19
        || audit.pending != 0
        || audit.active_animation_players == 0
    {
        capture.ready_frames = 0;
        return;
    }
    if capture.detail && !capture.focus_requested {
        camera_requests.write(LandscapeCameraRequest::FocusSelected);
        capture.focus_requested = true;
        return;
    }
    capture.ready_frames += 1;
    if capture.ready_frames < if capture.detail { 20 } else { 60 } {
        return;
    }
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        eprintln!(
            "Could not create screenshot directory {}: {error}",
            parent.display()
        );
        exit.write(bevy::app::AppExit::from_code(1));
        return;
    }
    if let Err(error) = std::fs::remove_file(&path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("Could not replace screenshot {}: {error}", path.display());
        exit.write(bevy::app::AppExit::from_code(1));
        return;
    }
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
    capture.request_sent = true;
}

#[cfg(not(target_arch = "wasm32"))]
fn finish_capture(
    capture: Res<CaptureState>,
    camera_report: Res<LandscapeCameraReport>,
    audit: Res<LandscapeAssetAudit>,
    state: Res<SessionState>,
    cameras: Query<(&Camera, &GlobalTransform), With<LandscapeCamera>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<bevy::app::AppExit>,
) {
    if !capture.request_sent {
        return;
    }
    let Some(path) = capture.path.as_ref() else {
        exit.write(bevy::app::AppExit::from_code(1));
        return;
    };
    // save_to_disk completes synchronously in its capture observer. Its
    // Captured marker can be removed before this Update system runs.
    if path.is_file() {
        let sidecar = path.with_extension("scene.json");
        let (wildlife_abundance, wildlife_species) = state
            .session
            .as_ref()
            .map(|session| {
                let snapshot = session.wildlife_snapshot();
                (
                    snapshot
                        .by_species
                        .iter()
                        .map(|count| count.abundance)
                        .sum::<f64>(),
                    snapshot
                        .by_species
                        .iter()
                        .filter(|count| count.abundance > 0.02)
                        .count(),
                )
            })
            .unwrap_or_default();
        let tiles = state
            .session
            .as_ref()
            .map(Session::snapshot)
            .unwrap_or_default();
        let viewport_size = windows
            .single()
            .ok()
            .map(|window| Vec2::new(window.width(), window.height()))
            .unwrap_or_default();
        let (tile_screen_centers, animals) =
            scene_screen_projections(&tiles, &audit, cameras.single().ok(), viewport_size);
        let details = serde_json::json!({
            "loadedModelFiles": audit.loaded_model_files,
            "expectedModelFiles": audit.expected_model_files,
            "pending": audit.pending,
            "failed": audit.failed,
            "activeAnimationPlayers": audit.active_animation_players,
            "animatedSpecies": audit.animated_species,
            "renderableAnimals": audit.renderable_animals,
            "spawnedHabitatModels": audit.spawned_habitat_models,
            "habitatModelCounts": audit.habitat_model_counts,
            "terrainTiles": audit.terrain_tiles,
            "animationTimeSum": audit.animation_time_sum,
            "wildlifeAbundance": wildlife_abundance,
            "wildlifeSpecies": wildlife_species,
            "selectedTile": state.selected_tile,
            "camera": camera_diagnostics(&camera_report),
            "tileScreenCenters": tile_screen_centers,
            "animals": animals
        })
        .to_string();
        if let Err(error) = std::fs::write(&sidecar, details) {
            eprintln!("Could not write scene audit {}: {error}", sidecar.display());
            exit.write(bevy::app::AppExit::from_code(1));
            return;
        }
        info!("Captured workbench to {}", path.display());
        exit.write(bevy::app::AppExit::Success);
    }
}

fn restore_or_create_session(mut state: ResMut<SessionState>) {
    match persistence::load_text() {
        Ok(Some(save)) => match Session::load(&save) {
            Ok(session) => {
                state.session = Some(session);
                state.message = Some("Restored saved sanctuary".to_owned());
            }
            Err(error) => {
                state.message = Some(format!("Save could not be loaded: {error}"));
                create_fresh_session(&mut state);
            }
        },
        Ok(None) => create_fresh_session(&mut state),
        Err(error) => {
            state.message = Some(error);
            create_fresh_session(&mut state);
        }
    }
    if state.selected_tile.is_none() {
        state.selected_tile = state.session.as_ref().and_then(|session| {
            let tiles = session.snapshot();
            tiles
                .iter()
                .find(|tile| tile.q == 0 && tile.r == 0)
                .or_else(|| tiles.first())
                .map(|tile| tile.id.clone())
        });
    }
}

fn create_fresh_session(state: &mut SessionState) {
    match Session::new() {
        Ok(session) => state.session = Some(session),
        Err(error) => state.message = Some(format!("Could not start restoration site: {error}")),
    }
}

fn setup_workbench(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    let font = fonts.add(Font::from_bytes(
        include_bytes!("../../../assets/ui/alegreya-regular.ttf").to_vec(),
    ));
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            Name::new("Restoration workbench UI"),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    bottom: px(0),
                    width: px(SIDEBAR_WIDTH),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::axes(px(17), px(15)),
                    row_gap: px(9),
                    overflow: Overflow::scroll_y(),
                    scrollbar_width: 4.0,
                    ..default()
                },
                ScrollPosition(Vec2::ZERO),
                BackgroundColor(PARCHMENT),
                BorderColor::all(PARCHMENT_DARK),
                RelativeCursorPosition::default(),
                UiSurface,
                Sidebar,
            ))
            .with_children(|side| spawn_sidebar(side, &font));

            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(SIDEBAR_WIDTH + 12.0),
                    right: px(14),
                    top: px(12),
                    min_height: px(52),
                    padding: UiRect::axes(px(16), px(8)),
                    column_gap: px(14),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(FOREST),
                BorderColor::all(BRASS),
                RelativeCursorPosition::default(),
                UiSurface,
            ))
            .with_children(|bar| spawn_topbar(bar, &font));

            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: px(15),
                    bottom: px(16),
                    width: px(275),
                    min_height: px(160),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(px(14)),
                    row_gap: px(8),
                    ..default()
                },
                BackgroundColor(PARCHMENT),
                BorderColor::all(BRASS),
                RelativeCursorPosition::default(),
                UiSurface,
            ))
            .with_children(|inspector| {
                spawn_text(inspector, "Selected habitat", 19.0, INK, &font);
                inspector.spawn((
                    Text::new("Select a hex to inspect its habitat."),
                    TextFont {
                        font: font.clone().into(),
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(INK),
                    HudLine::Inspector,
                ));
            });

            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(SIDEBAR_WIDTH + 16.0),
                    bottom: px(15),
                    max_width: px(560),
                    padding: UiRect::axes(px(12), px(8)),
                    ..default()
                },
                BackgroundColor(FOREST),
                BorderColor::all(BRASS),
                RelativeCursorPosition::default(),
                UiSurface,
            ))
            .with_children(|toast| {
                toast.spawn((
                    Text::new("Choose a tool, then click a hex to apply it."),
                    TextFont {
                        font: font.clone().into(),
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(PARCHMENT),
                    HudLine::Toast,
                ));
            });
        });
}

fn spawn_sidebar(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    spawn_text(parent, "EcoSim", 31.0, FOREST, font);
    spawn_text(parent, "Restoration sandbox", 16.0, INK, font);
    spawn_rule(parent);
    spawn_text(parent, "RESTORATION TOOLS", 12.0, FOREST_LIGHT, font);
    spawn_button(
        parent,
        "Inspect habitat  ·  Esc",
        WidgetAction::Inspect,
        px(36),
        false,
        font,
    );
    for tool in Tool::ALL {
        spawn_button(
            parent,
            tool.name(),
            WidgetAction::Tool(tool),
            px(38),
            false,
            font,
        );
    }
    spawn_rule(parent);
    spawn_text(parent, "MAP OVERLAY", 12.0, FOREST_LIGHT, font);
    for overlay in Overlay::ALL {
        spawn_button(
            parent,
            &overlay.legend(),
            WidgetAction::Overlay(overlay),
            px(34),
            false,
            font,
        );
    }
    parent.spawn((
        Text::new("Vitality: 0%         100%"),
        Node {
            flex_shrink: 0.0,
            ..default()
        },
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(11.0),
            ..default()
        },
        TextColor(FOREST_LIGHT),
        HudLine::Legend,
    ));
    spawn_rule(parent);
    spawn_text(parent, "SITE STATUS", 12.0, FOREST_LIGHT, font);
    parent.spawn((
        Text::new("61 marsh habitats · open ended"),
        Node {
            flex_shrink: 0.0,
            ..default()
        },
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(13.0),
            ..default()
        },
        TextColor(INK),
        HudLine::SiteStatus,
    ));
    parent.spawn((
        Text::new("Try native planting in a stressed patch. Inspect moisture and vitality, then watch the site recover."),
        Node {
            flex_shrink: 0.0,
            ..default()
        },
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(12.0),
            ..default()
        },
        TextColor(FOREST_LIGHT),
        HudLine::Goal,
    ));
    parent.spawn(Node {
        flex_grow: 1.0,
        ..default()
    });
    spawn_button(
        parent,
        "Advance one day  ·",
        WidgetAction::Step,
        px(36),
        false,
        font,
    );
    parent.spawn((
        Text::new("Click a hex to apply the selected tool.\nMiddle drag rotates and tilts\nRight drag or WASD pans · wheel zoom\nQ/E orbit · End focus · Home overview\nM toggles gentler motion"),
        Node {
            flex_shrink: 0.0,
            ..default()
        },
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(12.0),
            ..default()
        },
        TextColor(FOREST_LIGHT),
    ));
}

fn spawn_topbar(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    parent.spawn((
        Text::new("Restoration day 0 · Vitality 0% · Pollution 0%"),
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(15.0),
            ..default()
        },
        TextColor(PARCHMENT),
        HudLine::Metrics,
    ));
    parent.spawn(Node {
        flex_grow: 1.0,
        ..default()
    });
    spawn_button(
        parent,
        "Pause",
        WidgetAction::TogglePause,
        px(38),
        true,
        font,
    );
    spawn_button(parent, "1x", WidgetAction::Speed(1), px(38), true, font);
    spawn_button(parent, "3x", WidgetAction::Speed(3), px(38), true, font);
    spawn_button(parent, "Save", WidgetAction::Save, px(38), true, font);
    spawn_button(parent, "Load", WidgetAction::Load, px(38), true, font);
}

fn spawn_rule(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node {
            width: percent(100),
            height: px(1),
            margin: UiRect::vertical(px(2)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(PARCHMENT_DARK),
    ));
}

fn spawn_text(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    size: f32,
    color: Color,
    font: &Handle<Font>,
) {
    parent.spawn((
        Text::new(label),
        Node {
            flex_shrink: 0.0,
            ..default()
        },
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    ));
}

fn spawn_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: WidgetAction,
    height: Val,
    forest_style: bool,
    font: &Handle<Font>,
) {
    parent
        .spawn((
            Button,
            Node {
                width: if forest_style {
                    px(match action {
                        WidgetAction::TogglePause => 84.0,
                        WidgetAction::Speed(_) => 42.0,
                        WidgetAction::Save | WidgetAction::Load => 54.0,
                        _ => 86.0,
                    })
                } else {
                    percent(100)
                },
                height,
                padding: UiRect::horizontal(px(9)),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BorderColor::all(PARCHMENT_DARK),
            BackgroundColor(if forest_style {
                FOREST_LIGHT
            } else {
                PARCHMENT_DARK
            }),
            Text::new(label),
            TextFont {
                font: font.clone().into(),
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(if forest_style { PARCHMENT } else { INK }),
        ))
        .insert((WidgetButton(action), Name::new(label.to_owned())));
}

fn widget_actions(
    mut actions: Query<(&Interaction, &WidgetButton), Changed<Interaction>>,
    mut state: ResMut<SessionState>,
    mut controls: ResMut<RunControls>,
    readiness: Res<LandscapeSceneReadiness>,
) {
    for (interaction, button) in &mut actions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match button.0 {
            WidgetAction::Inspect => {
                controls.observing = true;
                state.message = Some("Inspecting habitats — no intervention selected".to_owned());
            }
            WidgetAction::Tool(tool) => {
                controls.tool = tool;
                controls.observing = false;
                state.message = Some(format!("{} selected — click a hex to apply", tool.name()));
            }
            WidgetAction::Overlay(overlay) => {
                controls.overlay = overlay;
                state.message = Some(format!("{} overlay", overlay.label()));
            }
            WidgetAction::TogglePause => controls.paused = !controls.paused,
            WidgetAction::Speed(speed) => controls.speed = speed,
            WidgetAction::Save => match state
                .session
                .as_ref()
                .ok_or_else(|| "Simulation is unavailable".to_owned())
                .and_then(Session::save)
            {
                Ok(save) => match persistence::save_text(&save) {
                    Ok(()) => state.message = Some("Sanctuary saved".to_owned()),
                    Err(error) => state.message = Some(error),
                },
                Err(error) => state.message = Some(format!("Could not save sanctuary: {error}")),
            },
            WidgetAction::Load => load_session(&mut state),
            WidgetAction::Step => {
                if !readiness.ready {
                    continue;
                }
                controls.paused = true;
                let result = state.session.as_mut().map(|session| session.advance(1));
                if let Some(Err(error)) = result {
                    state.message = Some(format!("Could not advance one day: {error}"));
                }
            }
        }
    }
}

fn load_session(state: &mut SessionState) {
    match persistence::load_text() {
        Ok(Some(save)) => match Session::load(&save) {
            Ok(session) => {
                state.session = Some(session);
                state.message = Some("Sanctuary loaded".to_owned());
            }
            Err(error) => state.message = Some(format!("Could not load sanctuary: {error}")),
        },
        Ok(None) => state.message = Some("No saved sanctuary was found".to_owned()),
        Err(error) => state.message = Some(error),
    }
}

fn style_buttons(
    controls: Res<RunControls>,
    mut buttons: Query<(
        &Interaction,
        &WidgetButton,
        &mut BackgroundColor,
        &mut TextColor,
        &mut Text,
    )>,
) {
    for (interaction, button, mut background, mut foreground, mut label) in &mut buttons {
        if matches!(button.0, WidgetAction::TogglePause) {
            let pause_label = if controls.paused { "Resume" } else { "Pause" };
            if label.0 != pause_label {
                label.0 = pause_label.to_owned();
            }
        }
        let active = match button.0 {
            WidgetAction::Inspect => controls.observing,
            WidgetAction::Tool(tool) => !controls.observing && tool == controls.tool,
            WidgetAction::Overlay(overlay) => overlay == controls.overlay,
            WidgetAction::TogglePause => controls.paused,
            WidgetAction::Speed(speed) => speed == controls.speed,
            _ => false,
        };
        match *interaction {
            Interaction::Pressed => {
                *background = BackgroundColor(BRASS);
                *foreground = TextColor(INK);
            }
            Interaction::Hovered => {
                *background = BackgroundColor(if active { FOREST_LIGHT } else { PARCHMENT });
                *foreground = TextColor(if active { PARCHMENT } else { FOREST });
            }
            Interaction::None => {
                let forest_style = matches!(
                    button.0,
                    WidgetAction::TogglePause
                        | WidgetAction::Speed(_)
                        | WidgetAction::Save
                        | WidgetAction::Load
                );
                *background = BackgroundColor(if active {
                    FOREST_LIGHT
                } else if forest_style {
                    FOREST
                } else {
                    PARCHMENT_DARK
                });
                *foreground = TextColor(if active || forest_style {
                    PARCHMENT
                } else {
                    INK
                });
            }
        }
    }
}

fn sidebar_scroll(
    mut wheel: MessageReader<MouseWheel>,
    sidebar: Single<(&mut ScrollPosition, &ComputedNode, &RelativeCursorPosition), With<Sidebar>>,
) {
    let (mut scroll, layout, cursor) = sidebar.into_inner();
    if !cursor.cursor_over() {
        let _ = wheel.read().count();
        return;
    }

    let delta: f32 = wheel
        .read()
        .map(|event| {
            event.y
                * match event.unit {
                    bevy::input::mouse::MouseScrollUnit::Line => 48.0,
                    bevy::input::mouse::MouseScrollUnit::Pixel => 1.0,
                }
        })
        .sum();
    let max_scroll = (layout.content_size.y - layout.size.y).max(0.0) * layout.inverse_scale_factor;
    scroll.y = (scroll.y - delta).clamp(0.0, max_scroll);
}

fn refresh_workbench(
    state: Res<SessionState>,
    controls: Res<RunControls>,
    readiness: Res<LandscapeSceneReadiness>,
    mut lines: Query<(&mut Text, &HudLine)>,
) {
    if !state.is_changed() && !controls.is_changed() && !readiness.is_changed() {
        return;
    }
    let Some(session) = state.session.as_ref() else {
        for (mut text, _) in &mut lines {
            text.0 = "The restoration session could not be started.".to_owned();
        }
        return;
    };
    let metrics: Metrics = session.metrics();
    let tiles = session.snapshot();
    let wildlife = session.wildlife_snapshot();
    let wildlife_abundance: f64 = wildlife
        .by_species
        .iter()
        .map(|count| count.abundance)
        .sum();
    for (mut text, kind) in &mut lines {
        match kind {
            HudLine::Metrics => {
                text.0 = format!(
                    "Day {:.0}   ·   Vitality {:.0}%   ·   Pollution {:.0}%   ·   Native plants {}   ·   Wildlife {:.0}",
                    metrics.sim_day,
                    metrics.mean_vitality * 100.0,
                    metrics.mean_pollution * 100.0,
                    metrics.total_plants,
                    wildlife_abundance
                );
            }
            HudLine::Inspector => {
                text.0 = match state
                    .selected_tile
                    .as_deref()
                    .and_then(|id| tiles.iter().find(|tile| tile.id == id))
                {
                    Some(tile) => {
                        let flora = tile
                            .plants
                            .iter()
                            .take(3)
                            .map(|plant| plant.species_id.replace('_', " "))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let fauna = tile
                            .fauna
                            .iter()
                            .filter(|fauna| fauna.abundance > 0.02)
                            .take(3)
                            .map(|fauna| {
                                let abundance = if fauna.abundance < 0.05 {
                                    "<0.1".to_owned()
                                } else {
                                    format!("{:.1}", fauna.abundance)
                                };
                                format!("{} {}", fauna.species_id.replace('_', " "), abundance)
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                        let fungi = tile
                            .fungi
                            .iter()
                            .filter(|fungus| fungus.fruiting)
                            .take(3)
                            .map(|fungus| fungus.species_id.replace('_', " "))
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!(
                            "{} · {}, {}\nElevation {:.2} · Vitality {:.0}%\nMoisture {:.0}% · Water {:.0}% · Pollution {:.0}%\nFlora: {}\nWildlife: {}\nFungi: {}\nNest box: {}",
                            tile.biome,
                            tile.q,
                            tile.r,
                            tile.elevation,
                            tile.vitality * 100.0,
                            tile.moisture * 100.0,
                            tile.standing_water * 100.0,
                            tile.pollution * 100.0,
                            if flora.is_empty() { "none" } else { &flora },
                            if fauna.is_empty() { "none" } else { &fauna },
                            if fungi.is_empty() { "none" } else { &fungi },
                            if tile.nest_box { "installed" } else { "none" }
                        )
                    }
                    None => "Select a hex to inspect its habitat.".to_owned(),
                };
            }
            HudLine::Toast => {
                text.0 = if !readiness.ready {
                    if readiness.asset_error {
                        "Landscape assets are unavailable. Check the assets/landscape folder and restart EcoSim."
                            .to_owned()
                    } else {
                        "Preparing the landscape and wildlife…".to_owned()
                    }
                } else {
                    state.message.clone().unwrap_or_else(|| {
                        format!(
                            "{} · {}",
                            if controls.observing {
                                "Click a hex to inspect"
                            } else {
                                "Click a hex to apply the selected tool"
                            },
                            if controls.paused {
                                "Paused"
                            } else {
                                "Restoration in progress"
                            }
                        )
                    })
                };
            }
            HudLine::Legend => {
                text.0 = match controls.overlay {
                    Overlay::Habitat => "Habitat: degraded to recovering".to_owned(),
                    Overlay::Vitality => "Vitality: 0% to 100%".to_owned(),
                    Overlay::Moisture => "Moisture: 0% to 100%".to_owned(),
                    Overlay::Pollution => "Pollution: 0% to 100%".to_owned(),
                };
            }
            HudLine::SiteStatus => {
                text.0 = format!(
                    "Recovered habitats: {} / 61 · Wildlife species: {}",
                    metrics.restored_tile_count,
                    wildlife
                        .by_species
                        .iter()
                        .filter(|count| count.abundance > 0.02)
                        .count()
                );
            }
            HudLine::Goal => {
                let milestone = session.milestone();
                text.0 = format!("{} · {}", milestone.title(), milestone.description());
            }
        }
    }
}

fn update_landscape_readiness(
    audit: Res<LandscapeAssetAudit>,
    state: Res<SessionState>,
    mut readiness: ResMut<LandscapeSceneReadiness>,
) {
    if readiness.ready {
        return;
    }
    if audit.pending == 0
        && (!audit.failed.is_empty() || audit.loaded_model_files < audit.expected_model_files)
    {
        readiness.asset_error = true;
    }
    let expects_animals = state.session.as_ref().is_some_and(|session| {
        session
            .snapshot()
            .iter()
            .any(|tile| tile.fauna.iter().any(|fauna| fauna.abundance > 0.02))
    });
    if landscape_scene_ready(&audit, expects_animals) {
        readiness.ready = true;
    }
}

fn landscape_scene_ready(audit: &LandscapeAssetAudit, expects_animals: bool) -> bool {
    audit.loaded_model_files == audit.expected_model_files
        && audit.expected_model_files == 19
        && audit.pending == 0
        && audit.failed.is_empty()
        && audit.terrain_tiles == 61
        && (!expects_animals
            || (audit.renderable_animals > 0 && audit.active_animation_players > 0))
}

fn advance_simulation(
    mut state: ResMut<SessionState>,
    controls: Res<RunControls>,
    readiness: Res<LandscapeSceneReadiness>,
) {
    if !readiness.ready || controls.paused {
        return;
    }
    let result = state
        .session
        .as_mut()
        .map(|session| session.advance(controls.speed));
    if let Some(Err(error)) = result {
        state.message = Some(format!("Simulation tick failed: {error}"));
    }
}

fn game_shortcuts(
    input: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<SessionState>,
    mut controls: ResMut<RunControls>,
    readiness: Res<LandscapeSceneReadiness>,
) {
    if input.just_pressed(KeyCode::Escape) {
        controls.observing = true;
    }
    if input.just_pressed(KeyCode::KeyM) {
        controls.reduced_motion = !controls.reduced_motion;
        state.message = Some(if controls.reduced_motion {
            "Gentler motion enabled".to_owned()
        } else {
            "Full motion enabled".to_owned()
        });
    }
    if input.just_pressed(KeyCode::Space) {
        controls.paused = !controls.paused;
    }
    if input.just_pressed(KeyCode::Digit1) {
        controls.tool = Tool::NativePlanting;
        controls.observing = false;
    }
    if input.just_pressed(KeyCode::Digit2) {
        controls.tool = Tool::Cleanse;
        controls.observing = false;
    }
    if input.just_pressed(KeyCode::Digit3) {
        controls.tool = Tool::Irrigate;
        controls.observing = false;
    }
    if input.just_pressed(KeyCode::Digit4) {
        controls.tool = Tool::Habitat;
        controls.observing = false;
    }
    if input.just_pressed(KeyCode::Digit5) {
        controls.speed = 1;
    }
    if input.just_pressed(KeyCode::Digit6) {
        controls.speed = 3;
    }
    if input.just_pressed(KeyCode::Digit7) {
        controls.speed = 6;
    }
    if input.just_pressed(KeyCode::Period) && readiness.ready {
        controls.paused = true;
        let result = state.session.as_mut().map(|session| session.advance(1));
        if let Some(Err(error)) = result {
            state.message = Some(format!("Could not advance one day: {error}"));
        }
    }
    if input.just_pressed(KeyCode::F5) {
        match state
            .session
            .as_ref()
            .ok_or_else(|| "Simulation is unavailable".to_owned())
            .and_then(Session::save)
        {
            Ok(save) => match persistence::save_text(&save) {
                Ok(()) => state.message = Some("Sanctuary saved".to_owned()),
                Err(error) => state.message = Some(error),
            },
            Err(error) => state.message = Some(format!("Could not save sanctuary: {error}")),
        }
    }
    if input.just_pressed(KeyCode::F9) {
        load_session(&mut state);
    }
}

fn process_tile_picks(
    mut picked: MessageReader<LandscapeTilePicked>,
    mut state: ResMut<SessionState>,
    controls: Res<RunControls>,
) {
    for event in picked.read() {
        let tile_info = state.session.as_ref().and_then(|session| {
            session
                .snapshot()
                .into_iter()
                .find(|tile| tile.id == event.tile_id)
                .map(|tile| (tile.id, tile.q, tile.r))
        });
        let Some((tile_id, q, r)) = tile_info else {
            continue;
        };
        state.selected_tile = Some(tile_id.clone());
        if controls.observing {
            state.message = Some(format!("Inspecting habitat at {q}, {r}"));
            continue;
        }
        let Some(session) = state.session.as_mut() else {
            continue;
        };
        if let Err(error) = session.apply_intervention(&tile_id, controls.tool) {
            state.message = Some(format!("Intervention failed: {error}"));
        } else {
            state.message = Some(format!("{} applied", controls.tool.name()));
        }
    }
}

fn sync_landscape_view(
    state: Res<SessionState>,
    controls: Res<RunControls>,
    mut view: ResMut<LandscapeView>,
) {
    let tiles = state
        .session
        .as_ref()
        .map(Session::snapshot)
        .unwrap_or_default();
    let selected_tile = state.selected_tile.clone().or_else(|| {
        tiles
            .iter()
            .find(|tile| tile.q == 0 && tile.r == 0)
            .or_else(|| tiles.first())
            .map(|tile| tile.id.clone())
    });
    let overlay = match controls.overlay {
        Overlay::Habitat => LandscapeOverlay::Habitat,
        Overlay::Vitality => LandscapeOverlay::Vitality,
        Overlay::Moisture => LandscapeOverlay::Moisture,
        Overlay::Pollution => LandscapeOverlay::Pollution,
    };
    if view.tiles != tiles
        || view.selected_tile != selected_tile
        || view.overlay != overlay
        || view.paused != controls.paused
        || view.speed != controls.speed
        || view.reduced_motion != controls.reduced_motion
    {
        view.tiles = tiles;
        view.selected_tile = selected_tile;
        view.overlay = overlay;
        view.paused = controls.paused;
        view.speed = controls.speed;
        view.reduced_motion = controls.reduced_motion;
    }
}

#[cfg(target_arch = "wasm32")]
fn restore_reduced_motion_preference(mut controls: ResMut<RunControls>) {
    controls.reduced_motion = web_sys::window()
        .and_then(|window| {
            window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|query| query.matches());
}

#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)]
fn emit_browser_scene_report(
    time: Res<Time>,
    camera_report: Res<LandscapeCameraReport>,
    audit: Res<LandscapeAssetAudit>,
    state: Res<SessionState>,
    controls: Res<RunControls>,
    cameras: Query<(&Camera, &GlobalTransform), With<LandscapeCamera>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut last_reported_second: Local<Option<u64>>,
) {
    let second = time.elapsed_secs().floor() as u64;
    if *last_reported_second == Some(second) {
        return;
    }
    *last_reported_second = Some(second);
    let (wildlife_abundance, wildlife_species) = state
        .session
        .as_ref()
        .map(|session| {
            let wildlife = session.wildlife_snapshot();
            (
                wildlife
                    .by_species
                    .iter()
                    .map(|count| count.abundance)
                    .sum::<f64>(),
                wildlife
                    .by_species
                    .iter()
                    .filter(|count| count.abundance > 0.02)
                    .count(),
            )
        })
        .unwrap_or_default();
    let tiles = state
        .session
        .as_ref()
        .map(Session::snapshot)
        .unwrap_or_default();
    let viewport_size = windows
        .single()
        .ok()
        .map(|window| Vec2::new(window.width(), window.height()))
        .unwrap_or_default();
    let (tile_screen_centers, animals) =
        scene_screen_projections(&tiles, &audit, cameras.single().ok(), viewport_size);
    let report = serde_json::json!({
        "loadedModelFiles": audit.loaded_model_files,
        "expectedModelFiles": audit.expected_model_files,
        "pending": audit.pending,
        "failed": audit.failed,
        "activeAnimationPlayers": audit.active_animation_players,
        "animatedSpecies": audit.animated_species,
        "renderableAnimals": audit.renderable_animals,
        "spawnedHabitatModels": audit.spawned_habitat_models,
        "habitatModelCounts": audit.habitat_model_counts,
        "terrainTiles": audit.terrain_tiles,
        "animationTimeSum": audit.animation_time_sum,
        "wildlifeAbundance": wildlife_abundance,
        "wildlifeSpecies": wildlife_species,
        "elapsedSeconds": time.elapsed_secs(),
        "reducedMotion": controls.reduced_motion,
        "paused": controls.paused,
        "observing": controls.observing,
        "activeTool": controls.tool.name(),
        "lastMessage": state.message,
        "tick": state.session.as_ref().map(Session::tick),
        "selectedTile": state.selected_tile,
        "camera": camera_diagnostics(&camera_report),
        "tileScreenCenters": tile_screen_centers,
        "animals": animals
    });
    let init = web_sys::CustomEventInit::new();
    init.set_detail(&wasm_bindgen::JsValue::from_str(&report.to_string()));
    if let (Some(window), Ok(event)) = (
        web_sys::window(),
        web_sys::CustomEvent::new_with_event_init_dict("ecosim:scene-report", &init),
    ) {
        let _ = window.dispatch_event(&event);
    }
}

fn camera_diagnostics(report: &LandscapeCameraReport) -> serde_json::Value {
    serde_json::json!({
        "target": report.target,
        "distance": report.distance,
        "yaw": report.yaw_radians,
        "pitch": report.pitch_radians,
        "verticalFov": report.vertical_fov_radians,
        "dragging": report.dragging,
        "perspective": report.perspective,
    })
}

#[cfg(test)]
mod scene_readiness_tests {
    use super::landscape_scene_ready;
    use crate::landscape::LandscapeAssetAudit;

    fn loaded_audit() -> LandscapeAssetAudit {
        LandscapeAssetAudit {
            habitat_model_counts: Default::default(),
            animated_species: Default::default(),
            loaded: 19,
            loaded_model_files: 19,
            expected_model_files: 19,
            pending: 0,
            failed: Vec::new(),
            active_animation_players: 0,
            renderable_animals: 0,
            spawned_habitat_models: 61,
            terrain_tiles: 61,
            animation_time_sum: 0.0,
            animal_world_positions: Vec::new(),
        }
    }

    #[test]
    fn empty_fauna_session_opens_after_assets_and_terrain_are_ready() {
        let audit = loaded_audit();

        assert!(landscape_scene_ready(&audit, false));
    }

    #[test]
    fn populated_fauna_session_waits_for_rendered_active_animals() {
        let mut audit = loaded_audit();

        assert!(!landscape_scene_ready(&audit, true));

        audit.renderable_animals = 1;
        assert!(!landscape_scene_ready(&audit, true));

        audit.active_animation_players = 1;
        assert!(landscape_scene_ready(&audit, true));
    }
}
