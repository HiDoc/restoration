//! The ground: hex positions, heights, meshes and overlay colours.

use super::LandscapeOverlay;
use super::surfaces::GROUND_TEXTURE_SPAN;
use bevy::asset::RenderAssetUsages;
use bevy::color::Mix;
use bevy::mesh::Indices;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use ecosim_restoration::TileSnapshot;

pub(super) const HEX_RADIUS: f32 = 5.0;
pub(super) const SQRT_3: f32 = 1.732_050_8;
pub(super) const TERRAIN_EDGE_SUBDIVISIONS: usize = 6;

/// Convert odd-row snapshot coordinates to the XZ plane used by the renderer.
pub(super) fn axial_to_world(q: i32, r: i32) -> (f32, f32) {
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

pub(super) fn terrain_hex_mesh(
    tile: &TileSnapshot,
    all: &[TileSnapshot],
    overlay: LandscapeOverlay,
) -> Mesh {
    let (center_world, ring_world) = terrain_surface_vertices(tile, all);
    let mut positions = vec![[0.0, 0.0, 0.0]];
    let mut normals = vec![[0.0, 1.0, 0.0]];
    // World coordinates, so that the ground texture runs on across hex borders.
    let ground_uv = |point: Vec3| [point.x / GROUND_TEXTURE_SPAN, point.z / GROUND_TEXTURE_SPAN];
    let mut uvs = vec![ground_uv(center_world)];
    let mut colors = vec![rgba(overlay_color(tile, overlay))];
    for (index, point) in ring_world.iter().enumerate() {
        let local = *point - center_world;
        positions.push([local.x, local.y, local.z]);
        normals.push([0.0, 1.0, 0.0]);
        uvs.push(ground_uv(*point));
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
    let count = positions.len();
    // U runs along X and V along Z: the frame the normal map is read in.
    mesh_from_attributes(positions, normals, uvs, colors, indices).with_inserted_attribute(
        Mesh::ATTRIBUTE_TANGENT,
        vec![[1.0_f32, 0.0, 0.0, -1.0]; count],
    )
}

pub(super) fn terrain_surface_vertices(
    tile: &TileSnapshot,
    all: &[TileSnapshot],
) -> (Vec3, Vec<Vec3>) {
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

/// A thin band just inside the hex border that follows the ground, relative to the tile center.
pub(super) fn selection_outline_mesh(tile: &TileSnapshot, all: &[TileSnapshot]) -> Mesh {
    const LIFT: f32 = 0.065;
    let (center, rim) = terrain_surface_vertices(tile, all);
    let positions: Vec<_> = rim
        .iter()
        .flat_map(|point| [0.93, 0.955].map(|reach| (*point - center) * reach + Vec3::Y * LIFT))
        .map(|point| point.to_array())
        .collect();
    let count = positions.len();
    let indices = (0..count as u32)
        .step_by(2)
        .flat_map(|inner| {
            let next = (inner + 2) % count as u32;
            [inner, next, inner + 1, inner + 1, next, next + 1]
        })
        .collect();
    mesh_from_attributes(
        positions,
        vec![[0.0, 1.0, 0.0]; count],
        vec![[0.0, 0.0]; count],
        vec![rgba(Color::WHITE); count],
        indices,
    )
}

pub(super) fn plane_mesh(width: f32, depth: f32) -> Mesh {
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

pub(super) fn mesh_from_attributes(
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

pub(super) fn overlay_color(tile: &TileSnapshot, overlay: LandscapeOverlay) -> Color {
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

pub(super) fn tile_height(tile: &TileSnapshot) -> f32 {
    ((tile.elevation as f32 - 0.48) * 2.8
        + (tile.vitality as f32 - 0.5) * 0.11
        + tile.standing_water as f32 * 0.06)
        .clamp(-0.32, 0.34)
}

pub(super) fn smooth_ground_height(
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

pub(super) fn terrain_signature(
    tile: &TileSnapshot,
    all: &[TileSnapshot],
    overlay: LandscapeOverlay,
) -> u64 {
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

pub(super) fn hash_noise(x: i32, y: i32) -> f32 {
    let mut value = (x as u32).wrapping_mul(0x9E37_79B9) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    (value as f32 / u32::MAX as f32).clamp(0.0, 1.0)
}

pub(super) fn stable_phase(id: &str, q: i32, r: i32, salt: u32) -> f32 {
    let mut hash = 2_166_136_261u32 ^ salt;
    for byte in id.bytes() {
        hash = (hash ^ byte as u32).wrapping_mul(16_777_619);
    }
    hash ^= q as u32;
    hash = hash.wrapping_mul(16_777_619) ^ r as u32;
    (hash as f32 / u32::MAX as f32) * std::f32::consts::TAU
}

pub(super) fn rgba(color: Color) -> [f32; 4] {
    let value = color.to_linear();
    [value.red, value.green, value.blue, value.alpha]
}
