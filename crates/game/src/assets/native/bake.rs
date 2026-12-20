//! Bake supported 26.3 variants. A bad model falls back per state, not per world.
use super::*;
use crate::{
    models::{self, DIRS, Face, Models, Variants},
    terrain::*,
};
use macroquad::prelude::{Vec3, vec2};
const NAMES: [&str; 6] = ["down", "up", "north", "south", "west", "east"];
const STATES: &[(u32, &str, &str)] = &[
    (GRASS, "grass_block", "snowy=false"),
    (STONE, "stone", ""),
    (WOOD, "oak_log", "axis=y"),
    (LOG_X, "oak_log", "axis=x"),
    (LOG_Z, "oak_log", "axis=z"),
    (BLOOM, "cherry_leaves", ""),
    (LEAF, "oak_leaves", ""),
    (SAND, "sand", ""),
    (EARTH, "dirt", ""),
    (SNOW, "snow_block", ""),
    (SLAB, "oak_slab", "type=bottom"),
    (SLAB_TOP, "oak_slab", "type=top"),
    (SLAB_DOUBLE, "oak_slab", "type=double"),
    (PLANKS, "oak_planks", ""),
    (TABLE, "crafting_table", ""),
    (GLOWSTONE, "glowstone", ""),
    (COBBLE, "cobblestone", ""),
    (BRICKS, "bricks", ""),
    (STONE_BRICKS, "stone_bricks", ""),
    (BOOKSHELF, "bookshelf", ""),
    (IRON_BLOCK, "iron_block", ""),
    (GOLD_BLOCK, "gold_block", ""),
];

fn turns(value: Option<&Value>) -> Option<usize> {
    let Some(value) = value else { return Some(0) };
    let angle = value.as_i64()?;
    (angle % 90 == 0).then_some((angle / 90).rem_euclid(4) as usize)
}
fn rotate(mut p: Vec3, x: usize, y: usize) -> Vec3 {
    for _ in 0..x {
        p = Vec3::new(p.x, p.z, -p.y);
    }
    for _ in 0..y {
        p = Vec3::new(-p.z, p.y, p.x);
    }
    p
}
fn array<const N: usize>(v: &Value) -> Option<[f32; N]> {
    let values = v.as_array()?;
    if values.len() != N {
        return None;
    }
    let mut result = [0.; N];
    for (out, v) in result.iter_mut().zip(values) {
        *out = v.as_f64()? as f32;
        if !(0.0..=16.0).contains(out) {
            return None;
        }
    }
    Some(result)
}

struct Baker<'a, R> {
    packs: &'a mut Pack<R>,
    atlas: &'a mut RgbaImage,
    slots: HashMap<String, u32>,
    next: u32,
}

impl<R: Read + Seek> Baker<'_, R> {
    fn texture(&mut self, tex: &str) -> Option<u32> {
        let path = resource(tex, "textures", "png");
        if let Some(&slot) = self.slots.get(&path) {
            return Some(slot);
        }
        if self.next >= BAR[1] / TILE * GRID + BAR[0] / TILE {
            return None;
        }
        let pixels = tile(&png(self.packs, tex)?, 0, WHITE);
        let slot = self.next;
        put(self.atlas, slot, &pixels);
        self.slots.insert(path, slot);
        self.next += 1;
        Some(slot)
    }

    fn bake(&mut self, id: u32, variant: &Value) -> Option<(Vec<Face>, bool)> {
        if variant.get("uvlock").and_then(Value::as_bool) == Some(true) {
            return None;
        }
        let x = turns(variant.get("x"))?;
        let y = turns(variant.get("y"))?;
        let dir = |i: usize| rotate(DIRS[i].as_vec3(), x, y).as_ivec3();
        let data = definition(self.packs, variant.get("model")?.as_str()?);
        let elements = data.elements.as_ref()?.as_array()?;
        if elements.len() > 32 {
            return None;
        }
        let mut faces = Vec::new();
        let mut opaque = false;
        for elem in elements {
            if elem.get("rotation").is_some() {
                return None;
            }
            let low = Vec3::from_array(array(elem.get("from")?)?) / 16.;
            let high = Vec3::from_array(array(elem.get("to")?)?) / 16.;
            if !low.cmplt(high).all() {
                return None;
            }
            let sides = elem.get("faces")?.as_object()?;
            let start = faces.len();
            for (i, key) in NAMES.iter().enumerate() {
                let Some(side) = sides.get(*key) else {
                    continue;
                };
                let texture = side.get("texture")?.as_str()?;
                // This layer has already been combined with the side tile.
                if id == GRASS && texture == "#overlay" {
                    continue;
                }
                let name = if let Some(alias) = texture.strip_prefix('#') {
                    resolve(&data.textures, alias)?
                } else {
                    texture
                };
                let slot = self.texture(name)?;
                let points = models::corners(i, low, high);
                let mut uv = if let Some(v) = side.get("uv") {
                    let [u, v, s, t] = array(v)?;
                    [vec2(u, v), vec2(u, t), vec2(s, t), vec2(s, v)].map(|p| p / 16.)
                } else {
                    points.map(|v| models::default_uv(i, v))
                };
                uv.rotate_left(turns(side.get("rotation"))?);
                let center = Vec3::splat(0.5);
                let points = points.map(|p| rotate(p - center, x, y) + center);
                let cull = if let Some(value) = side.get("cullface") {
                    let k = value.as_str()?;
                    Some(dir(NAMES.iter().position(|&n| n == k)?))
                } else {
                    None
                };
                faces.push(Face {
                    points,
                    uv,
                    normal: dir(i),
                    cull,
                    slot,
                    shade: elem.get("shade").and_then(Value::as_bool).unwrap_or(true),
                });
            }
            opaque |= low == Vec3::ZERO && high == Vec3::ONE && faces.len() - start == 6;
        }
        (!faces.is_empty()).then_some((faces, opaque))
    }
    fn state(&mut self, id: u32, block: &str, property: &str) -> Option<Variants> {
        let state = json(self.packs, &resource(block, "blockstates", "json"))?;
        let variants = state.get("variants")?;
        let value = variants.get(property).or_else(|| variants.get(""))?;
        let list = value
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_else(|| std::slice::from_ref(value));
        if list.is_empty() || list.len() > 32 {
            return None;
        }
        let mut choices = Vec::new();
        let mut opaque = true;
        let mut total = 0i32;
        for v in list {
            let weight = match v.get("weight") {
                Some(w) => i32::try_from(w.as_u64()?).ok()?,
                None => 1,
            };
            if weight <= 0 {
                return None;
            }
            total = total.checked_add(weight)?;
            let (faces, solid) = self.bake(id, v)?;
            choices.push((weight, faces));
            opaque &= solid;
        }
        Some(Variants { choices, opaque })
    }
}

pub(super) fn load<R: Read + Seek>(
    packs: &mut Pack<R>,
    atlas: &mut RgbaImage,
    slots: HashMap<String, u32>,
) -> Models {
    let mut baker = Baker {
        packs,
        atlas,
        slots,
        next: GOLD_BLOCK,
    };
    let mut models = Models::default();
    let mut count = 0;
    for &(id, name, property) in STATES {
        if let Some(state) = baker.state(id, name, property) {
            models.0[id as usize] = state;
            count += 1;
        }
    }
    eprintln!("Loaded {count}/{} JSON block states", STATES.len());
    models
}
