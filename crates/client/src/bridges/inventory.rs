use std::sync::LazyLock;

use anyhow::Result;
use image::{Rgba, RgbaImage};
use serde::Deserialize;

const ASSET_ROOT: &str = "https://assets.mcasset.cloud/26.1.2/assets/minecraft";
const MODEL_DEPTH_LIMIT: usize = 8;
pub const ITEM_ICON_SIZE: f32 = 32.0;
pub const BLOCK_CUBE_SIZE: f32 = 20.0;
pub const ICON_RENDER_SCALE: f32 = 4.0;
pub const ARMOR_SLOTS: [u32; 5] = [39, 38, 37, 36, 40];
const TOP_BRIGHTNESS: f32 = 1.0;
const NORTH_BRIGHTNESS: f32 = 0.8;
const EAST_BRIGHTNESS: f32 = 0.6;
const CUBE_TILT_DEGREES: f32 = -30.0;
const CUBE_TURN_DEGREES: f32 = -45.0;

static ASSET_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent(crate::rest::USER_AGENT)
        .build()
        .unwrap_or_default()
});

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
pub struct ArmorTrim {
    pub pattern: String,
    pub material: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventorySlot {
    pub slot: u32,
    #[serde(rename = "type")]
    pub item_type: String,
    pub amount: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enchanted: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim: Option<ArmorTrim>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeInventory {
    pub server_id: String,
    pub minecraft_uuid: String,
    #[serde(default)]
    pub minecraft_name: String,
    #[serde(default)]
    pub inventory: Vec<InventorySlot>,
    #[serde(default)]
    pub ender_chest: Vec<InventorySlot>,
    pub captured_at: String,
}

pub fn merge_inventory(inventories: &mut Vec<BridgeInventory>, update: BridgeInventory) {
    inventories.retain(|existing| existing.server_id != update.server_id);
    inventories.push(update);
}

pub fn armor_pieces_json(snapshot: Option<&BridgeInventory>) -> String {
    let piece = |slot: u32| {
        snapshot
            .and_then(|snapshot| snapshot.inventory.iter().find(|item| item.slot == slot))
            .and_then(|item| serde_json::to_value(item).ok())
    };
    let mut pieces = serde_json::Map::new();
    for (name, slot) in [("head", 39), ("chest", 38), ("legs", 37), ("feet", 36)] {
        if let Some(item) = piece(slot) {
            pieces.insert(name.to_owned(), item);
        }
    }
    serde_json::Value::Object(pieces).to_string()
}

pub fn minecraft_skin_url(uuid: &str) -> String {
    let id = uuid.trim().to_lowercase().replace('-', "");
    format!("https://minotar.net/skin/{id}")
}

pub fn item_name(item_type: &str) -> String {
    item_type
        .trim_start_matches("minecraft:")
        .split('_')
        .map(|word| {
            let mut characters = word.chars();
            match characters.next() {
                Some(first) => first.to_uppercase().chain(characters).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn strip_namespace(reference: &str) -> &str {
    reference.trim_start_matches("minecraft:")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockFaces {
    pub up: String,
    pub north: String,
    pub east: String,
}

#[derive(Deserialize)]
struct ItemModelRef {
    #[serde(rename = "type")]
    #[serde(default)]
    model_type: Option<String>,
    #[serde(default)]
    model: Option<String>,
}

#[derive(Deserialize)]
struct ItemDefinition {
    #[serde(default)]
    model: Option<ItemModelRef>,
}

#[derive(Deserialize, Default)]
struct ModelJson {
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    textures: std::collections::BTreeMap<String, String>,
}

async fn fetch_json<T: serde::de::DeserializeOwned>(path: &str) -> Result<Option<T>> {
    let response = ASSET_CLIENT
        .get(format!("{ASSET_ROOT}/{path}"))
        .send()
        .await?;
    if !response.status().is_success() {
        return Ok(None);
    }
    Ok(Some(response.json().await?))
}

async fn fetch_bytes(url: &str) -> Result<Option<Vec<u8>>> {
    let response = ASSET_CLIENT.get(url).send().await?;
    if !response.status().is_success() {
        return Ok(None);
    }
    Ok(Some(response.bytes().await?.to_vec()))
}

fn texture_url(reference: &str) -> String {
    format!("{ASSET_ROOT}/textures/{}.png", strip_namespace(reference))
}

pub fn resolve_texture(
    textures: &std::collections::BTreeMap<String, String>,
    key: &str,
) -> Option<String> {
    let mut value = textures.get(key)?;
    for _ in 0..MODEL_DEPTH_LIMIT {
        let Some(alias) = value.strip_prefix('#') else {
            break;
        };
        value = textures.get(alias)?;
    }
    (!value.starts_with('#')).then(|| texture_url(value))
}

async fn resolve_cube(model_reference: &str) -> Result<Option<BlockFaces>> {
    let mut textures = std::collections::BTreeMap::new();
    let mut current = Some(strip_namespace(model_reference).to_owned());
    for _ in 0..MODEL_DEPTH_LIMIT {
        let Some(model_path) = current.clone() else {
            break;
        };
        if model_path == "block/cube" {
            break;
        }
        let Some(model) = fetch_json::<ModelJson>(&format!("models/{model_path}.json")).await?
        else {
            return Ok(None);
        };
        for (key, value) in model.textures {
            textures.entry(key).or_insert(value);
        }
        current = model
            .parent
            .map(|parent| strip_namespace(&parent).to_owned());
    }
    if current.as_deref() != Some("block/cube") {
        return Ok(None);
    }
    Ok(
        match (
            resolve_texture(&textures, "up"),
            resolve_texture(&textures, "north"),
            resolve_texture(&textures, "east"),
        ) {
            (Some(up), Some(north), Some(east)) => Some(BlockFaces { up, north, east }),
            _ => None,
        },
    )
}

pub async fn fetch_block_faces(item_id: &str) -> Result<Option<BlockFaces>> {
    let Some(definition) = fetch_json::<ItemDefinition>(&format!("items/{item_id}.json")).await?
    else {
        return Ok(None);
    };
    let Some(model) = definition.model else {
        return Ok(None);
    };
    let model_type = model.model_type.as_deref().unwrap_or_default();
    if model_type == "minecraft:special" && item_id.ends_with("shulker_box") {
        let texture = format!("{ASSET_ROOT}/textures/block/{item_id}.png");
        return Ok(Some(BlockFaces {
            up: texture.clone(),
            north: texture.clone(),
            east: texture,
        }));
    }
    match model.model.as_deref() {
        Some(reference)
            if model_type == "minecraft:model" && reference.starts_with("minecraft:block/") =>
        {
            resolve_cube(reference).await
        }
        _ => Ok(None),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SlotIconPixels {
    Block(RgbaImage),
    Item(RgbaImage),
    Missing,
}

async fn decode_texture(url: &str) -> Option<RgbaImage> {
    let bytes = fetch_bytes(url).await.ok().flatten()?;
    image::load_from_memory(&bytes)
        .ok()
        .map(|decoded| decoded.to_rgba8())
}

pub async fn load_slot_icon(item_type: &str) -> SlotIconPixels {
    let item_id = strip_namespace(item_type).to_owned();
    if let Ok(Some(faces)) = fetch_block_faces(&item_id).await {
        let up = decode_texture(&faces.up).await;
        let north = decode_texture(&faces.north).await;
        let east = decode_texture(&faces.east).await;
        return SlotIconPixels::Block(render_block_cube(
            up.as_ref(),
            north.as_ref(),
            east.as_ref(),
            ICON_RENDER_SCALE,
        ));
    }
    for source in [
        format!("{ASSET_ROOT}/textures/item/{item_id}.png"),
        format!("{ASSET_ROOT}/textures/block/{item_id}.png"),
    ] {
        if let Some(texture) = decode_texture(&source).await {
            let size = (ITEM_ICON_SIZE * ICON_RENDER_SCALE) as u32;
            return SlotIconPixels::Item(upscale_pixelated(&texture, size, size));
        }
    }
    SlotIconPixels::Missing
}

pub fn upscale_pixelated(texture: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    image::imageops::resize(texture, width, height, image::imageops::FilterType::Nearest)
}

type Point3 = [f32; 3];

fn rotate_x(point: Point3, degrees: f32) -> Point3 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [
        point[0],
        point[1] * cos - point[2] * sin,
        point[1] * sin + point[2] * cos,
    ]
}

fn rotate_y(point: Point3, degrees: f32) -> Point3 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [
        point[0] * cos + point[2] * sin,
        point[1],
        -point[0] * sin + point[2] * cos,
    ]
}

fn view_transform(point: Point3) -> Point3 {
    rotate_x(rotate_y(point, CUBE_TURN_DEGREES), CUBE_TILT_DEGREES)
}

#[derive(Clone, Copy)]
enum CubeFace {
    Up,
    North,
    East,
}

impl CubeFace {
    fn local(self, x: f32, y: f32) -> Point3 {
        let half = BLOCK_CUBE_SIZE / 2.0;
        match self {
            CubeFace::Up => [x, -half, y],
            CubeFace::North => [x, y, half],
            CubeFace::East => [half, y, -x],
        }
    }

    fn brightness(self) -> f32 {
        match self {
            CubeFace::Up => TOP_BRIGHTNESS,
            CubeFace::North => NORTH_BRIGHTNESS,
            CubeFace::East => EAST_BRIGHTNESS,
        }
    }

    fn projected(self, x: f32, y: f32) -> Point3 {
        view_transform(self.local(x, y))
    }
}

const FACES: [CubeFace; 3] = [CubeFace::Up, CubeFace::North, CubeFace::East];

pub fn block_cube_bounds() -> ([f32; 2], [f32; 2]) {
    let half = BLOCK_CUBE_SIZE / 2.0;
    let mut min = [f32::MAX, f32::MAX];
    let mut max = [f32::MIN, f32::MIN];
    for face in FACES {
        for (x, y) in [(-half, -half), (half, -half), (-half, half), (half, half)] {
            let point = face.projected(x, y);
            min = [min[0].min(point[0]), min[1].min(point[1])];
            max = [max[0].max(point[0]), max[1].max(point[1])];
        }
    }
    (min, max)
}

fn blend(target: &mut Rgba<u8>, source: [f32; 4]) {
    let alpha = source[3] / 255.0;
    if alpha <= 0.0 {
        return;
    }
    let existing_alpha = target[3] as f32 / 255.0;
    let out_alpha = alpha + existing_alpha * (1.0 - alpha);
    for channel in 0..3 {
        let mixed = (source[channel] * alpha
            + target[channel] as f32 * existing_alpha * (1.0 - alpha))
            / out_alpha.max(f32::EPSILON);
        target[channel] = mixed.round().clamp(0.0, 255.0) as u8;
    }
    target[3] = (out_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
}

pub fn render_block_cube(
    up: Option<&RgbaImage>,
    north: Option<&RgbaImage>,
    east: Option<&RgbaImage>,
    scale: f32,
) -> RgbaImage {
    let (min, max) = block_cube_bounds();
    let width = ((max[0] - min[0]) * scale).ceil() as u32;
    let height = ((max[1] - min[1]) * scale).ceil() as u32;
    let mut output = RgbaImage::new(width.max(1), height.max(1));
    let half = BLOCK_CUBE_SIZE / 2.0;

    let mut ordered: Vec<(CubeFace, Option<&RgbaImage>, f32)> = [
        (CubeFace::Up, up),
        (CubeFace::North, north),
        (CubeFace::East, east),
    ]
    .into_iter()
    .map(|(face, texture)| (face, texture, face.projected(0.0, 0.0)[2]))
    .collect();
    ordered.sort_by(|first, second| first.2.total_cmp(&second.2));

    for (face, texture, _depth) in ordered {
        let Some(texture) = texture else {
            continue;
        };
        let origin = face.projected(-half, -half);
        let along_u = face.projected(half, -half);
        let along_v = face.projected(-half, half);
        let u_axis = [along_u[0] - origin[0], along_u[1] - origin[1]];
        let v_axis = [along_v[0] - origin[0], along_v[1] - origin[1]];
        let determinant = u_axis[0] * v_axis[1] - u_axis[1] * v_axis[0];
        if determinant.abs() < f32::EPSILON {
            continue;
        }
        let brightness = face.brightness();
        for pixel_y in 0..output.height() {
            for pixel_x in 0..output.width() {
                let screen_x = min[0] + (pixel_x as f32 + 0.5) / scale - origin[0];
                let screen_y = min[1] + (pixel_y as f32 + 0.5) / scale - origin[1];
                let u = (screen_x * v_axis[1] - screen_y * v_axis[0]) / determinant;
                let v = (u_axis[0] * screen_y - u_axis[1] * screen_x) / determinant;
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let texel_x = ((u * texture.width() as f32) as u32).min(texture.width() - 1);
                let texel_y = ((v * texture.height() as f32) as u32).min(texture.height() - 1);
                let texel = texture.get_pixel(texel_x, texel_y);
                blend(
                    output.get_pixel_mut(pixel_x, pixel_y),
                    [
                        texel[0] as f32 * brightness,
                        texel[1] as f32 * brightness,
                        texel[2] as f32 * brightness,
                        texel[3] as f32,
                    ],
                );
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(color: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(16, 16, Rgba(color))
    }

    #[test]
    fn item_names_are_title_cased_without_namespace() {
        assert_eq!(item_name("minecraft:diamond_sword"), "Diamond Sword");
        assert_eq!(item_name("stone"), "Stone");
    }

    #[test]
    fn inventory_updates_replace_the_same_server() {
        let snapshot = |server: &str, captured: &str| BridgeInventory {
            server_id: server.to_owned(),
            minecraft_uuid: "uuid".to_owned(),
            minecraft_name: "Steve".to_owned(),
            inventory: Vec::new(),
            ender_chest: Vec::new(),
            captured_at: captured.to_owned(),
        };
        let mut inventories = vec![snapshot("survival", "1"), snapshot("lobby", "1")];
        merge_inventory(&mut inventories, snapshot("survival", "2"));
        assert_eq!(inventories.len(), 2);
        assert_eq!(inventories[1].captured_at, "2");
    }

    #[test]
    fn texture_aliases_resolve_through_hashes() {
        let textures: std::collections::BTreeMap<String, String> =
            [("all", "minecraft:block/stone"), ("up", "#all")]
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .collect();
        assert_eq!(
            resolve_texture(&textures, "up").as_deref(),
            Some("https://assets.mcasset.cloud/26.1.2/assets/minecraft/textures/block/stone.png")
        );
        assert_eq!(resolve_texture(&textures, "north"), None);
    }

    #[test]
    fn cube_projection_is_symmetric_and_shades_each_face() {
        let (min, max) = block_cube_bounds();
        assert!((min[0] + max[0]).abs() < 0.01);
        let white = solid([255, 255, 255, 255]);
        let cube = render_block_cube(Some(&white), Some(&white), Some(&white), 4.0);
        let center_x = cube.width() / 2;
        let top = cube.get_pixel(center_x, cube.height() / 5);
        let left = cube.get_pixel(cube.width() / 4, cube.height() * 3 / 5);
        let right = cube.get_pixel(cube.width() * 3 / 4, cube.height() * 3 / 5);
        assert_eq!(top[0], 255);
        assert_eq!(left[0], 204);
        assert_eq!(right[0], 153);
        assert_eq!(cube.get_pixel(0, 0)[3], 0);
    }

    #[test]
    fn upscaling_keeps_hard_pixel_edges() {
        let mut texture = RgbaImage::new(2, 1);
        texture.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        texture.put_pixel(1, 0, Rgba([0, 0, 255, 255]));
        let scaled = upscale_pixelated(&texture, 8, 4);
        assert_eq!(scaled.get_pixel(3, 2)[0], 255);
        assert_eq!(scaled.get_pixel(4, 2)[2], 255);
    }
}
