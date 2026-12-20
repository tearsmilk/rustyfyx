//! Optional client resources. Read members directly and never unpack or run a JAR.
mod pixels;
const TILE: u32 = 64;
const GRID: u32 = 8;
pub const WIDTH: u32 = GRID * TILE;
pub const HEIGHT: u32 = 9 * TILE;
// Slots 37..39 form a 192x64 strip for HUD sprites. 40..72 are water frames.
const WATER_START: u32 = 40;
pub const BAR: [u32; 4] = [320, 256, 182, 22];
pub const SELECT: [u32; 4] = [320, 280, 24, 23];
pub const AIM: [u32; 4] = [346, 280, 15, 15];

pub struct Atlas {
    pub models: crate::models::Models,
    pub rgba: Vec<u8>,
}
impl Atlas {
    pub fn builtin() -> Self {
        Self {
            models: Default::default(),
            rgba: pixels::atlas().into_raw(),
        }
    }
    pub fn load() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            native::load()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self::builtin()
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    mod bake;
    use super::{AIM, Atlas, BAR, GRID, SELECT, TILE};
    use image::{
        RgbaImage,
        imageops::{self, FilterType},
    };
    use serde_json::Value;
    use std::{
        collections::HashMap,
        env,
        fs::File,
        io::{Cursor, Read, Seek},
        path::PathBuf,
    };
    use zip::ZipArchive;

    const WHITE: [u8; 3] = [255; 3];
    const MAX_ENTRY: u64 = 4 * 1024 * 1024;
    type Pack<R> = Vec<ZipArchive<R>>;

    fn local_paths(
        cwd: &std::path::Path,
        executable_dir: Option<&std::path::Path>,
    ) -> Vec<PathBuf> {
        let resources = executable_dir
            .filter(|p| p.ends_with("Contents/MacOS"))
            .and_then(|p| p.parent())
            .map(|p| p.join("Resources"));
        ["client.jar", "resourcepack.zip"]
            .into_iter()
            .filter_map(|name| {
                std::iter::once(cwd)
                    .chain(executable_dir)
                    .chain(resources.as_deref())
                    .map(|p| p.join(name))
                    .find(|p| p.is_file())
            })
            .collect()
    }

    pub fn load() -> Atlas {
        let paths: Vec<PathBuf> = match env::var_os("RUSTYFYX_RESOURCES") {
            Some(paths) => env::split_paths(&paths).collect(),
            None => {
                let executable = env::current_exe().ok();
                let cwd = env::current_dir().unwrap_or_default();
                local_paths(
                    &cwd,
                    executable.as_deref().and_then(std::path::Path::parent),
                )
            }
        };
        let mut packs = Vec::new();
        for path in paths {
            let file = File::open(&path).map_err(zip::result::ZipError::Io);
            match file.and_then(ZipArchive::new) {
                Ok(pack) => {
                    eprintln!("Resource archive: {}", path.display());
                    packs.push(pack);
                }
                Err(e) => eprintln!("Skipping {}: {e}", path.display()),
            }
        }
        if packs.is_empty() {
            return Atlas::builtin();
        }
        build(&mut packs)
    }

    fn entry<R: Read + Seek>(pack: &mut ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
        let mut f = pack.by_name(name).ok()?;
        if f.size() > MAX_ENTRY {
            return None;
        }
        let mut bytes = Vec::new();
        (&mut f).take(MAX_ENTRY + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() as u64 <= MAX_ENTRY).then_some(bytes)
    }

    fn resource(name: &str, folder: &str, extension: &str) -> String {
        let (namespace, path) = name.split_once(':').unwrap_or(("minecraft", name));
        format!("assets/{namespace}/{folder}/{path}.{extension}")
    }

    fn png<R: Read + Seek>(packs: &mut Pack<R>, name: &str) -> Option<RgbaImage> {
        read_png(packs, name, None)
    }

    fn read_png<R: Read + Seek>(
        packs: &mut Pack<R>,
        name: &str,
        sprite: Option<[u32; 2]>,
    ) -> Option<RgbaImage> {
        let path = resource(name, "textures", "png");
        packs.iter_mut().rev().find_map(|pack| {
            let bytes = entry(pack, &path)?;
            let mut reader =
                image::io::Reader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
            let mut limits = image::io::Limits::default();
            limits.max_image_width = Some(if sprite.is_some() { 2048 } else { 512 });
            limits.max_image_height = Some(16384);
            limits.max_alloc = Some(48 * 1024 * 1024);
            reader.limits(limits);
            let im = reader.decode().ok()?.to_rgba8();
            let w = im.width();
            let h = im.height();
            let valid = match sprite {
                Some([width, height]) => w * height == h * width,
                None => h >= w && h % w == 0,
            };
            valid.then_some(im)
        })
    }

    // Resolve child overrides first, then aliases against the combined texture table.
    // Cap both walks so cyclic parents and texture references cannot stall startup.
    #[derive(Default)]
    struct Definition {
        textures: HashMap<String, String>,
        elements: Option<Value>,
    }
    fn json<R: Read + Seek>(packs: &mut Pack<R>, path: &str) -> Option<Value> {
        packs.iter_mut().rev().find_map(|pack| {
            let bytes = entry(pack, path)?;
            serde_json::from_slice(&bytes).ok()
        })
    }
    fn definition<R: Read + Seek>(packs: &mut Pack<R>, model: &str) -> Definition {
        let mut name = model.to_owned();
        let mut data = Definition::default();
        for _ in 0..12 {
            let path = resource(&name, "models", "json");
            let Some(mut json) = json(packs, &path) else {
                break;
            };
            if data.elements.is_none() {
                data.elements = json.get_mut("elements").map(Value::take);
            }
            if let Some(fields) = json.get("textures").and_then(Value::as_object) {
                for (key, value) in fields {
                    if let Some(v) = value.as_str() {
                        data.textures
                            .entry(key.clone())
                            .or_insert_with(|| v.to_owned());
                    }
                }
            }
            let Some(parent) = json.get("parent").and_then(Value::as_str) else {
                break;
            };
            name = parent.to_owned();
        }
        data
    }
    fn resolve<'a>(table: &'a HashMap<String, String>, mut key: &'a str) -> Option<&'a str> {
        for _ in 0..16 {
            let value = table.get(key)?;
            match value.strip_prefix('#') {
                Some(alias) => key = alias,
                None => return Some(value),
            }
        }
        None
    }

    // 26.3 ColorMapColorUtil.get, with the non-snowy plains climate.
    fn climate(temp: f32, rain: f32) -> (u32, u32) {
        let temp = f64::from(temp);
        (
            ((1. - temp) * 255.) as u32,
            ((1. - f64::from(rain) * temp) * 255.) as u32,
        )
    }
    fn biome<R: Read + Seek>(packs: &mut Pack<R>, name: &str, fallback: [u8; 3]) -> [u8; 3] {
        let (x, y) = climate(0.8, 0.4);
        if let Some(map) = png(packs, name).filter(|m| m.dimensions() == (256, 256)) {
            let [r, g, b, _] = map.get_pixel(x, y).0;
            [r, g, b]
        } else {
            fallback
        }
    }

    fn tile(src: &RgbaImage, frame: u32, color: [u8; 3]) -> RgbaImage {
        let edge = src.width();
        let square = imageops::crop_imm(src, 0, edge * frame, edge, edge);
        let mut out = imageops::resize(&*square, TILE, TILE, FilterType::Nearest);
        for p in out.pixels_mut() {
            for (c, tint) in p.0.iter_mut().zip(color) {
                *c = (u16::from(*c) * u16::from(tint) / 255) as u8;
            }
        }
        out
    }
    fn put(atlas: &mut RgbaImage, index: u32, pixels: &RgbaImage) {
        imageops::replace(
            atlas,
            pixels,
            (index % GRID * TILE).into(),
            (index / GRID * TILE).into(),
        );
    }

    fn build<R: Read + Seek>(packs: &mut Pack<R>) -> Atlas {
        let mut atlas = super::pixels::atlas();
        let grass = biome(packs, "colormap/grass", [145, 189, 89]);
        let leaves = biome(packs, "colormap/foliage", [119, 171, 47]);
        let mut slots = HashMap::new();
        let mut loaded = 0;
        // Keep indices in sync with terrain.frag. 40..72 hold water frames.
        for (index, block, key, fallback, color) in [
            (0, "grass_block", "top", "grass_block_top", grass),
            (1, "stone", "all", "stone", WHITE),
            (2, "oak_log", "side", "oak_log", WHITE),
            (3, "cherry_leaves", "all", "cherry_leaves", WHITE),
            (4, "oak_leaves", "all", "oak_leaves", leaves),
            (5, "sand", "all", "sand", WHITE),
            (7, "dirt", "all", "dirt", WHITE),
            (8, "snow_block", "all", "snow", WHITE),
            (9, "grass_block", "side", "grass_block_side", WHITE),
            (10, "oak_log", "end", "oak_log_top", WHITE),
            (11, "grass_block", "bottom", "dirt", WHITE),
            (12, "oak_planks", "all", "oak_planks", WHITE),
            (13, "crafting_table", "up", "crafting_table_top", WHITE),
            (14, "crafting_table", "north", "crafting_table_front", WHITE),
            (15, "crafting_table", "east", "crafting_table_side", WHITE),
            (16, "glowstone", "all", "glowstone", WHITE),
            (17, "cobblestone", "all", "cobblestone", WHITE),
            (18, "bricks", "all", "bricks", WHITE),
            (19, "stone_bricks", "all", "stone_bricks", WHITE),
            (20, "bookshelf", "side", "bookshelf", WHITE),
            (21, "iron_block", "all", "iron_block", WHITE),
            (22, "gold_block", "all", "gold_block", WHITE),
        ] {
            let table = definition(packs, &format!("block/{block}")).textures;
            let fallback = format!("block/{fallback}");
            let name = resolve(&table, key).unwrap_or(&fallback);
            let Some(src) = png(packs, name) else {
                continue;
            };
            let mut pixels = tile(&src, 0, color);
            if index == 9 {
                let overlay =
                    resolve(&table, "overlay").unwrap_or("block/grass_block_side_overlay");
                if let Some(layer) = png(packs, overlay) {
                    imageops::overlay(&mut pixels, &tile(&layer, 0, grass), 0, 0);
                }
            }
            // Fast, opaque foliage matches the current solid-face culling rules.
            if index == 3 || index == 4 {
                for p in pixels.pixels_mut() {
                    if p[3] < 128 {
                        p.0 = if index == 3 {
                            [114, 60, 79, 255]
                        } else {
                            [24, 60, 21, 255]
                        };
                    }
                }
            }
            slots
                .entry(resource(name, "textures", "png"))
                .or_insert(index);
            put(&mut atlas, index, &pixels);
            loaded += 1;
        }
        if let Some(src) = png(packs, "block/water_still") {
            let frames = src.height() / src.width();
            for i in 0..32 {
                put(
                    &mut atlas,
                    super::WATER_START + i,
                    &tile(&src, i % frames, [63, 118, 228]),
                );
            }
            loaded += 1;
        }
        eprintln!("Loaded {loaded}/23 block texture slots");
        let models = bake::load(packs, &mut atlas, slots);
        let mut sprites = 0;
        for (name, [x, y, w, h]) in [
            ("hotbar", BAR),
            ("hotbar_selection", SELECT),
            ("crosshair", AIM),
        ] {
            if let Some(im) = read_png(packs, &format!("gui/sprites/hud/{name}"), Some([w, h])) {
                let sized = imageops::resize(&im, w, h, FilterType::Nearest);
                imageops::replace(&mut atlas, &sized, x.into(), y.into());
                sprites += 1;
            }
        }
        eprintln!("Loaded {sprites}/3 HUD sprites");
        Atlas {
            models,
            rgba: atlas.into_raw(),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::io::Write;
        fn pack(files: &[(&str, &[u8])]) -> ZipArchive<Cursor<Vec<u8>>> {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for (path, bytes) in files {
                zip.start_file(*path, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(bytes).unwrap();
            }
            ZipArchive::new(zip.finish().unwrap()).unwrap()
        }
        fn pixel(r: u8) -> Vec<u8> {
            let mut data = Cursor::new(Vec::new());
            RgbaImage::from_pixel(1, 1, image::Rgba([r, 15, 27, 255]))
                .write_to(&mut data, image::ImageFormat::Png)
                .unwrap();
            data.into_inner()
        }
        #[test]
        fn rectangular_hud_sprites_replace_only_their_own_region() {
            let mut data = Cursor::new(Vec::new());
            RgbaImage::from_pixel(364, 44, image::Rgba([22, 91, 117, 127]))
                .write_to(&mut data, image::ImageFormat::Png)
                .unwrap();
            let bar = "assets/minecraft/textures/gui/sprites/hud/hotbar.png";
            let wrong_shape = pack(&[(bar, &pixel(42))]);
            let atlas = build(&mut vec![pack(&[(bar, data.get_ref())]), wrong_shape]);
            let original = Atlas::builtin();
            let at = |x: u32, y: u32| ((y * GRID * TILE + x) * 4) as usize;
            for x in [BAR[0], BAR[0] + BAR[2] - 1] {
                let i = at(x, BAR[1]);
                assert_eq!(&atlas.rgba[i..i + 4], &[22, 91, 117, 127]);
            }
            let start = at(SELECT[0], SELECT[1]);
            assert!(atlas.rgba[start..] == original.rgba[start..]);
        }

        #[test]
        fn launcher_and_app_bundle_lookup_respects_user_overrides() {
            use std::fs;
            let root = env::temp_dir().join(format!("rustyfyx-resources-{}", std::process::id()));
            let app = root.join("Rustyfyx.app/Contents");
            let bin = app.join("MacOS");
            let res = app.join("Resources");
            let game = root.join("Application Support/Rustyfyx");
            fs::create_dir(&root).unwrap();
            for dir in [&bin, &res, &game] {
                fs::create_dir_all(dir).unwrap();
            }
            for path in [
                res.join("client.jar"),
                bin.join("resourcepack.zip"),
                res.join("resourcepack.zip"),
            ] {
                fs::write(path, []).unwrap();
            }
            assert_eq!(
                local_paths(&game, Some(&bin)),
                [res.join("client.jar"), bin.join("resourcepack.zip")]
            );
            fs::write(game.join("client.jar"), []).unwrap();
            assert_eq!(
                local_paths(&game, Some(&bin)),
                [game.join("client.jar"), bin.join("resourcepack.zip")]
            );
            fs::remove_dir_all(root).unwrap();
        }

        #[test]
        fn colormap_uses_java_float_temperature() {
            assert_eq!(climate(0.8, 0.4), (50, 173));
        }
        #[test]
        fn child_aliases_and_last_valid_pack_win() {
            let path = "assets/example/textures/block/custom.png";
            let base = pack(&[
                (
                    "assets/minecraft/models/block/stone.json",
                    br##"{"parent":"block/test","textures":{"base":"example:block/custom"}}"##,
                ),
                (
                    "assets/minecraft/models/block/test.json",
                    br##"{"textures":{"all":"#base","base":"block/unused"}}"##,
                ),
                (path, &pixel(42)),
            ]);
            let atlas = build(&mut vec![
                base,
                pack(&[(path, &pixel(88))]),
                pack(&[(path, b"bad")]),
            ]);
            let start = 4 * TILE as usize;
            assert_eq!(&atlas.rgba[start..start + 4], &[88, 15, 27, 255]);
            assert_eq!(&atlas.rgba[..4], &Atlas::builtin().rgba[..4]);
        }
        #[test]
        fn missing_textures_and_cycles_are_safe() {
            let aliases = HashMap::from([
                ("a".to_string(), "#b".into()),
                ("b".to_string(), "#a".into()),
            ]);
            assert_eq!(resolve(&aliases, "a"), None);
            let mut packs = vec![pack(&[(
                "assets/minecraft/models/block/stone.json",
                br#"{"parent":"block/stone"}"#,
            )])];
            assert!(build(&mut packs).rgba == Atlas::builtin().rgba);
        }

        #[test]
        fn blockstate_turns_inherited_element_and_its_cull_direction() {
            use crate::terrain::{LOG_X, LOG_Z};
            use macroquad::prelude::{IVec3, vec2};
            let pack=pack(&[
                ("assets/minecraft/blockstates/oak_log.json",br#"{"variants":{"axis=x":{"model":"demo:beam","x":90,"y":90},"axis=z":{"model":"demo:beam","x":45}}}"#),
                ("assets/demo/models/beam.json",br#"{"parent":"demo:parent","textures":{"cap":"demo:tiles"}}"#),
                ("assets/demo/models/parent.json",br##"{"elements":[{"from":[0,0,0],"to":[16,8,16],"faces":{"up":{"texture":"#cap","uv":[0,0,8,16],"rotation":90,"cullface":"up"}}}]}"##),
                ("assets/demo/textures/tiles.png",&pixel(99))
            ]);
            let atlas = build(&mut vec![pack]);
            let faces = atlas.models.faces(LOG_X, [0; 3]);
            assert_eq!(faces.len(), 1);
            let f = &faces[0];
            assert_eq!(f.normal, IVec3::X);
            assert_eq!(f.cull, Some(IVec3::X));
            assert!(f.points.iter().all(|p| p.x == 0.5));
            assert_eq!(f.uv[0], vec2(0., 1.));
            assert_eq!(f.uv[1], vec2(0.5, 1.));
            assert_eq!(f.slot, crate::terrain::GOLD_BLOCK);
            assert!(!atlas.models.opaque(LOG_X));
            assert_eq!(atlas.models.faces(LOG_Z, [0; 3]).len(), 6);
        }

        #[test]
        fn weights_and_multipart_geometry_survive_baking() {
            use crate::terrain::STONE;
            let pack=pack(&[
                ("assets/minecraft/blockstates/stone.json",br#"{"variants":{"":[{"model":"demo:pillar","weight":3},{"model":"demo:pillar","weight":5,"y":90}]}}"#),
                ("assets/demo/models/pillar.json",br#"{"elements":[
                    {"from":[0,0,0],"to":[16,2,16],"faces":{"up":{"texture":"demo:tiles"}}},
                    {"from":[4,2,4],"to":[12,16,12],"faces":{"north":{"texture":"demo:tiles"}}}
                ]}"#),
                ("assets/demo/textures/tiles.png",&pixel(76))
            ]);
            let atlas = build(&mut vec![pack]);
            let variants = &atlas.models.0[STONE as usize];
            assert_eq!(variants.choices.len(), 2);
            assert_eq!(variants.choices[1].0, 5);
            assert_eq!(variants.choices[0].1.len(), 2);
            assert_eq!(variants.choices[0].1[1].uv[0].x, 0.25);
            assert!(!variants.opaque);
        }
    }
}
