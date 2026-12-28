//! What the ground, leaves and water are made of.

use bevy::asset::RenderAssetUsages;
use bevy::gltf::GltfMaterialName;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Width of ground, in world units, that one copy of the texture covers.
pub(super) const GROUND_TEXTURE_SPAN: f32 = 22.0;
const TEXTURE_SIZE: usize = 1024;
/// Cells across the texture in the broadest noise layer; every further layer doubles them.
const BROADEST_CELLS: i32 = 4;
const NOISE_LAYERS: i32 = 7;
const BUMP_STRENGTH: f32 = 8.0;
/// Deeper than the model's own colour, so that the sky shows in it.
const WATER: Color = Color::linear_rgb(0.03, 0.16, 0.20);

/// Soil relief as tiling noise: tint, slope, and occlusion with roughness all come from one height.
pub(super) fn ground_material(images: &mut Assets<Image>) -> StandardMaterial {
    let heights: Vec<f32> = (0..TEXTURE_SIZE * TEXTURE_SIZE)
        .map(|index| soil_height(index % TEXTURE_SIZE, index / TEXTURE_SIZE))
        .collect();
    let height = |x: usize, y: usize| heights[(y % TEXTURE_SIZE) * TEXTURE_SIZE + x % TEXTURE_SIZE];
    let mut texture = |format, texel: &dyn Fn(usize, usize) -> Vec3| {
        let data = (0..TEXTURE_SIZE * TEXTURE_SIZE)
            .flat_map(|index| {
                let value = texel(index % TEXTURE_SIZE, index / TEXTURE_SIZE) * 255.0;
                [value.x as u8, value.y as u8, value.z as u8, 255]
            })
            .collect();
        images.add(tiling_image(data, format))
    };
    let tint = texture(TextureFormat::Rgba8UnormSrgb, &|x, y| {
        let light = (0.45 + height(x, y) * 0.95).min(1.0);
        Vec3::new(light, light, light * 0.94)
    });
    let slope = texture(TextureFormat::Rgba8Unorm, &|x, y| {
        let across = height(x + TEXTURE_SIZE - 1, y) - height(x + 1, y);
        let down = height(x, y + TEXTURE_SIZE - 1) - height(x, y + 1);
        Vec3::new(across * BUMP_STRENGTH, down * BUMP_STRENGTH, 1.0).normalize() * 0.5 + 0.5
    });
    // Red is occlusion, green is roughness, blue is metallic.
    let occlusion_roughness = texture(TextureFormat::Rgba8Unorm, &|x, y| {
        let h = height(x, y);
        Vec3::new((0.45 + h).min(1.0), 1.0 - h * 0.3, 0.0)
    });
    StandardMaterial {
        base_color_texture: Some(tint),
        normal_map_texture: Some(slope),
        occlusion_texture: Some(occlusion_roughness.clone()),
        metallic_roughness_texture: Some(occlusion_roughness),
        perceptual_roughness: 1.0,
        reflectance: 0.3,
        ..default()
    }
}

fn tiling_image(data: Vec<u8>, format: TextureFormat) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: TEXTURE_SIZE as u32,
            height: TEXTURE_SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// Height from 0 to 1 at a texel, summed over noise layers from broad to fine.
fn soil_height(x: usize, y: usize) -> f32 {
    let (mut sum, mut weight, mut total) = (0.0, 1.0, 0.0);
    for layer in 0..NOISE_LAYERS {
        let cells = BROADEST_CELLS << layer;
        let scale = cells as f32 / TEXTURE_SIZE as f32;
        sum += weight * tiling_noise(Vec2::new(x as f32, y as f32) * scale, cells, layer);
        total += weight;
        weight *= 0.8;
    }
    sum / total
}

/// Smooth value noise that repeats every `cells` units, so that the texture tiles without a seam.
fn tiling_noise(point: Vec2, cells: i32, layer: i32) -> f32 {
    let corner = point.floor();
    let (column, row) = (corner.x as i32, corner.y as i32);
    let blend = point - corner;
    let blend = blend * blend * (3.0 - 2.0 * blend);
    let value = |column: i32, row: i32| {
        lattice_value(column.rem_euclid(cells), row.rem_euclid(cells), layer)
    };
    let top = value(column, row).lerp(value(column + 1, row), blend.x);
    let bottom = value(column, row + 1).lerp(value(column + 1, row + 1), blend.x);
    top.lerp(bottom, blend.y)
}

fn lattice_value(column: i32, row: i32, layer: i32) -> f32 {
    let mut hash = (column as u32).wrapping_mul(374_761_393)
        ^ (row as u32).wrapping_mul(668_265_263)
        ^ (layer as u32).wrapping_mul(2_246_822_519);
    hash = (hash ^ (hash >> 13)).wrapping_mul(1_274_126_177);
    ((hash ^ (hash >> 16)) & 0xffff) as f32 / 65_535.0
}

/// Lets sunlight through foliage and smooths water, by the material names set in
/// `scripts/generate-landscape-assets.py`.
pub(super) fn refine_model_materials(
    parts: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (name, handle) in &parts {
        let foliage = ["leaf", "pine", "willow", "grass"]
            .iter()
            .any(|kind| name.starts_with(kind));
        let water = name.starts_with("water");
        if !(foliage || water) {
            continue;
        }
        let Some(mut material) = materials.get_mut(&handle.0) else {
            continue;
        };
        if foliage {
            material.diffuse_transmission = 0.45;
        } else {
            material.base_color = WATER;
            material.perceptual_roughness = 0.18;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::{AssetApp, AssetPlugin};

    #[test]
    fn every_new_pond_leaves_the_shared_water_material_the_same() {
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<StandardMaterial>()
            .add_systems(Update, refine_model_materials);
        let water = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let mut color_after_a_new_pond = || {
            app.world_mut().spawn((
                GltfMaterialName("water".into()),
                MeshMaterial3d(water.clone()),
            ));
            app.update();
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            materials.get(&water).unwrap().base_color
        };
        let first = color_after_a_new_pond();
        assert_eq!(color_after_a_new_pond(), first);
    }

    #[test]
    fn soil_noise_tiles_without_a_seam_and_stays_in_range() {
        for layer in 0..NOISE_LAYERS {
            let cells = BROADEST_CELLS << layer;
            for step in 0..50 {
                let along = step as f32 * 0.37;
                let left = tiling_noise(Vec2::new(0.0, along), cells, layer);
                let right = tiling_noise(Vec2::new(cells as f32, along), cells, layer);
                assert!((left - right).abs() < 0.0001);
                assert!((0.0..=1.0).contains(&left));
            }
        }
    }
}
