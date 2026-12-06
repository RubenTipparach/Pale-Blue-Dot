//! The interface's kit (`stone-and-wood-ui`, tasks section 1): the smooth
//! Blender renders of the rock, the dressed stone and the carved oak, the
//! kit's pixel font, the body font, the colour tokens and the UI scale.
//!
//! **Smooth, sampled linear: the owner's own exception for the UI.** The
//! owner, 2026-11-14: "Smooth is the best ... start working the current UI as
//! the wood + rendered smooth rock". The kit's pieces are the Cycles renders
//! (`docs/mockups/ui/rendered/hires/`, 8 texels a native pixel; the rock
//! panels 4), not reduced to pixel art, so they are sampled LINEAR. Nothing
//! else changes: the item icons inside a slot and the kit's bitmap font stay
//! pixel art sampled nearest, and every world texture stays nearest
//! (CLAUDE.md, "Terrain textures use nearest point sampling").
//!
//! **Baked for the scale it is shown at.** A render at 8x drawn at 2x would be
//! minified four to one by a sampler with no mip chain, which shimmers. So
//! each piece is resampled once, on the CPU, to exactly the screen's pixels
//! per native pixel (premultiplied, Catmull-Rom), and drawn about one texel a
//! pixel; when the window crosses a step of the UI scale it is baked again
//! into the same handles. Every slice margin is the drawn margin times that
//! scale, read from `assets/ui/slices.json` (the art's own file, so no margin
//! is restated in Rust).
//!
//! **Loaded at once, not by the asset server.** The loading screen is the
//! first frame the window shows (CLAUDE.md, "A loading screen on boot"); an
//! asynchronous load would draw it a few frames without its slab. The PNGs
//! are decoded here, in `Plugin::finish`, before the first frame.
//!
//! **One integer UI scale.** max(1, floor(physical height / 450)): 2 at 900
//! and 1080, 3 at 1440, 4 at 2160 (design section 6). `UiScale` is set so
//! that the window's own scale factor times it is that whole number, so a
//! native pixel is always a whole number of screen pixels. Every `px()` in
//! the interface is in native pixels.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, TextureAtlas, TextureAtlasLayout};
use bevy::prelude::*;
use bevy::sprite::{BorderRect, SliceScaleMode, TextureSlicer};
use bevy::text::Font;
use bevy::ui::UiSystems;
use bevy::window::PrimaryWindow;
use image::{ImageBuffer, Rgba, RgbaImage};
pub use pbd_core::locale::{Localized, tr, tr_with};

/// The window height that buys one more step of UI scale.
pub const SCALE_STEP_PX: u32 = 450;

/// The UI scale for a window this many physical pixels tall: a whole number,
/// never below one (design section 6).
pub fn ui_scale_for(physical_height: u32) -> u32 {
    (physical_height / SCALE_STEP_PX).max(1)
}

/// The assets folder (the same one `AssetPlugin` is pointed at).
pub fn assets_dir() -> PathBuf {
    crate::paths::assets_dir()
}

// ---------------------------------------------------------------- tokens
//
// One module of colours (spec delta, "One palette module for the
// interface"): every UI file takes its colours from here. The values are
// `ui_art.py`'s, every one Sweaft-64; the pairs a player reads are measured
// in `tokens_clear_four_and_a_half_to_one` below.

const fn hex(rgb: u32) -> Color {
    Color::srgb(
        ((rgb >> 16) & 0xff) as f32 / 255.0,
        ((rgb >> 8) & 0xff) as f32 / 255.0,
        (rgb & 0xff) as f32 / 255.0,
    )
}

/// Body text on a stone face.
pub const TEXT: Color = hex(0xeab798);
/// Secondary text.
pub const TEXT_DIM: Color = hex(0xcfaa81);
/// Carved titles on a face, key names.
pub const TITLE: Color = hex(0xfaaf5c);
/// A stone plaque's label, inlaid chalk; the open stone tab's label.
pub const LABEL: Color = hex(0xfffefe);
/// A disabled plaque's label.
pub const LABEL_DIM: Color = hex(0x92a3b2);
/// A shut tab's label.
pub const TAB_DIM: Color = hex(0xbfcad7);
/// Letters and ticks cut into the compass strip.
pub const CUT: Color = hex(0x011c34);
/// The N on the compass, red inlay.
pub const NORTH: Color = hex(0x4a051e);
/// A waypoint's pin on the compass, the map pin's red (`waypoints`).
pub const WAYPOINT: Color = hex(0xd63a2e);
/// A title or label cut into oak.
pub const OAK_LABEL: Color = hex(0x010000);
/// Focus and selection: the one glow.
pub const RUNE: Color = hex(0x84e3b5);
/// The rune's dim step: a slider's filled groove.
pub const RUNE_DIM: Color = hex(0x53998b);
/// A panel's stone face.
pub const FACE: Color = hex(0x1f3b52);
/// The floor of a slot, groove or window.
pub const WELL: Color = hex(0x011c34);
/// Outlines and the shadow under carved letters.
pub const INK: Color = hex(0x010000);
/// The mid stone a hovered plaque turns to.
pub const STONE_MID: Color = hex(0x5d778d);
/// Behind the loading slab.
pub const NIGHT: Color = hex(0x010e1a);
/// Over the world behind an out-of-play (timber) menu.
/// The sire's side of the breeding screen, its genes and its bar.
pub const SIRE: Color = Color::srgb(0.48, 0.74, 0.88);
/// The dam's side.
pub const DAM: Color = Color::srgb(0.90, 0.52, 0.62);
/// A warning line: close kin, a lack.
pub const WARN: Color = Color::srgb(0.93, 0.42, 0.36);
/// Behind the map and the field guide: the night sea.
pub const BACKDROP: Color = Color::srgb(0.03, 0.07, 0.13);
/// The planet under a map overlay in a small map (the field guide's range
/// thumbnail), dimmed as the map screen greys it.
pub const MAP_DIM: Color = Color::srgb(0.55, 0.55, 0.58);
pub const DIMMER: Color = Color::srgba(1.0 / 255.0, 14.0 / 255.0, 26.0 / 255.0, 0.45);

// ---------------------------------------------------------------- spacing
//
// One spacing scale (`ui-cleanup` design 4.3), native px: gaps, margins and a
// panel's padding over its frame's inset are one of these.

/// The smallest step: a frame's padding over its inset; a tight gap.
pub const S1: f32 = 2.0;
/// A row's gap.
pub const S2: f32 = 4.0;
/// A HUD piece's margin from the window's edge.
pub const S3: f32 = 6.0;
pub const S4: f32 = 8.0;
pub const S5: f32 = 12.0;

/// The shadow under a line of body text: one native pixel down and right,
/// in ink. (Bevy's default is 4 px, which at a UI scale of 2 reads as a
/// second copy of the line, 8 px off.)
pub fn text_shadow() -> TextShadow {
    TextShadow {
        offset: Vec2::splat(1.0),
        color: INK,
    }
}

/// WCAG 2 contrast between two colours.
pub fn contrast(a: Color, b: Color) -> f32 {
    let lum = |c: Color| {
        let c = c.to_linear();
        0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

// ---------------------------------------------------------------- slices.json

/// One piece of the kit as `slices.json` describes it: its native size and,
/// for a 9-slice, its margins in native pixels (top, right, bottom, left).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub w: u32,
    pub h: u32,
    pub slice: Option<[u32; 4]>,
    /// Its side strips carry detail, so they are tiled at their own length
    /// rather than stretched (`"sides": "tile"`; `ui-cleanup` design 1.2 C).
    pub tile_sides: bool,
    /// Where a frame's face starts inside its moulding, native px
    /// (`"inset"`; `ui-cleanup` design 1.3). None for a piece text never
    /// sits in.
    pub inset: Option<u32>,
}

/// What the game reads from `assets/ui/slices.json`.
#[derive(Clone, Debug, Default)]
pub struct Slices {
    pub pieces: HashMap<String, Piece>,
    /// Each in-play rock panel's native size, borders included.
    pub rock_panels: HashMap<String, (u32, u32)>,
    /// Render texels a native pixel: the pieces (8) and the rock panels (4).
    pub render_px: u32,
    pub rock_px: u32,
}

impl Slices {
    pub fn parse(text: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let int = |v: &serde_json::Value| v.as_u64().map(|n| n as u32);
        let render_px = v["render_px_per_native_px"]
            .as_u64()
            .ok_or("no render_px")? as u32;
        let rock_px = v["rock_px"].as_u64().ok_or("no rock_px")? as u32;
        let mut pieces = HashMap::new();
        for (name, p) in v["pieces"].as_object().ok_or("no pieces")? {
            let w = int(&p["w"]).ok_or_else(|| format!("{name}: no w"))?;
            let h = int(&p["h"]).ok_or_else(|| format!("{name}: no h"))?;
            let slice = match &p["slice"] {
                serde_json::Value::Null => None,
                serde_json::Value::Number(n) => Some([n.as_u64().unwrap_or(0) as u32; 4]),
                serde_json::Value::Array(a) if a.len() == 4 => {
                    let m: Vec<u32> = a.iter().filter_map(int).collect();
                    (m.len() == 4).then(|| [m[0], m[1], m[2], m[3]])
                }
                other => return Err(format!("{name}: slice {other}")),
            };
            let tile_sides = p["sides"].as_str() == Some("tile");
            let inset = int(&p["inset"]);
            pieces.insert(
                name.clone(),
                Piece {
                    w,
                    h,
                    slice,
                    tile_sides,
                    inset,
                },
            );
        }
        let mut rock_panels = HashMap::new();
        for (name, size) in v["rock_panels"].as_object().ok_or("no rock_panels")? {
            let (Some(w), Some(h)) = (int(&size[0]), int(&size[1])) else {
                return Err(format!("rock panel {name}"));
            };
            rock_panels.insert(name.clone(), (w, h));
        }
        Ok(Self {
            pieces,
            rock_panels,
            render_px,
            rock_px,
        })
    }

    pub fn load() -> Self {
        let path = assets_dir().join("ui/slices.json");
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        Self::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    pub fn piece(&self, name: &str) -> Piece {
        *self
            .pieces
            .get(name)
            .unwrap_or_else(|| panic!("slices.json has no piece {name}"))
    }
}

// ---------------------------------------------------------------- the pieces

/// The stone pieces the game draws, by their name in `slices.json` (the file
/// is `assets/ui/stone/<name>.png`).
pub const STONE: [&str; 43] = [
    "frame",
    "lintel",
    "slot-idle",
    "slot-hover",
    "slot-selected",
    "slot-disabled",
    "button-idle",
    "button-hover",
    "button-pressed",
    "button-disabled",
    "button-focus",
    "slider-track",
    "check-off",
    "check-on",
    "tooltip",
    "bar",
    "fill-progress",
    "compass",
    "compass-pointer",
    "compass-town",
    "arrow",
    "map-frame",
    "emblem",
    "slot-hex-idle",
    "slot-hex-hover",
    "slot-hex-filled",
    "close-idle",
    "close-hover",
    "close-pressed",
    "close-disabled",
    "key",
    // The pump house's pictures (`vehicle-yards` 17, tools/art/ui_pump.py).
    "pump-body",
    "pump-handle-up",
    "pump-handle-mid",
    "pump-handle-down",
    "pump-tank-0",
    "pump-tank-1",
    "pump-tank-2",
    "pump-tank-3",
    "pump-tank-4",
    "pump-tank-5",
    "pump-tank-6",
    "pump-tank-7",
];

/// The oak pieces the timber menus draw (`assets/ui/oak/<name>.png`; named
/// `oak/<name>` in `slices.json`).
pub const OAK: [&str; 16] = [
    "frame",
    "lintel",
    "button-idle",
    "button-hover",
    "button-pressed",
    "button-disabled",
    "button-focus",
    "tab-open",
    "tab-shut",
    "slider-knob",
    "tooltip",
    "close-idle",
    "close-hover",
    "close-pressed",
    "close-disabled",
    "key",
];

/// The rock panels the game draws, by their name in `rock_panels`
/// (`assets/ui/rock/rock-<w>x<h>.png`).
pub const ROCKS: [&str; 4] = ["pack", "loading", "pack-wide", "chest"];

/// Which set a control is drawn in: dressed stone in play, carved oak out of
/// play (owner, 2026-11-14: "main menu I think should use the timber stuff,
/// but the game I like the rock stuff", "pause menu = timber too").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Set {
    Stone,
    Oak,
}

impl Set {
    /// The key a piece of this set is filed under.
    pub fn key(self, piece: &str) -> String {
        match self {
            Set::Stone => piece.to_string(),
            Set::Oak => format!("oak/{piece}"),
        }
    }
}

/// A decoded render, kept so the kit can be baked again at another scale.
struct Source {
    handle: Handle<Image>,
    pixels: Arc<RgbaImage>,
    /// Render texels a native pixel in `pixels`.
    per_native: u32,
    /// A frame with no centre (the map's): the face inside its margins is
    /// cleared, since a slicer always draws one.
    hollow: Option<[u32; 4]>,
    /// A 9-slice: its outermost native pixel, the render's background ring,
    /// is cleared (`ui-cleanup` design 1.2 A).
    trim: bool,
}

/// The kit's bitmap font (`assets/fonts/kit-font.png` + `.json`): 5 x 7
/// capitals, digits and punctuation, drawn as whole texels, nearest.
#[derive(Clone, Debug)]
pub struct KitFont {
    pub image: Handle<Image>,
    pub layout: Handle<TextureAtlasLayout>,
    /// Atlas index and width of each glyph.
    pub glyphs: HashMap<char, (usize, u32)>,
    pub height: u32,
    pub spacing: u32,
    pub space: u32,
}

impl KitFont {
    /// A glyph for `c`: lower case is drawn as upper, and anything the font
    /// lacks as its `?`.
    pub fn glyph(&self, c: char) -> Option<(usize, u32)> {
        let up = c.to_ascii_uppercase();
        self.glyphs
            .get(&up)
            .or_else(|| self.glyphs.get(&'?'))
            .copied()
    }

    /// The width of `text` in native pixels.
    pub fn width(&self, text: &str) -> u32 {
        let mut w = 0;
        let mut n = 0;
        for c in text.chars() {
            w += if c == ' ' {
                self.space
            } else {
                self.glyph(c).map_or(0, |g| g.1)
            };
            n += 1;
        }
        w + self.spacing * n.max(1u32).saturating_sub(1)
    }
}

/// The kit: every piece's handle, its margins, the fonts and the scale the
/// pieces are baked for.
#[derive(Resource)]
pub struct UiKit {
    pub slices: Slices,
    /// Screen pixels a native pixel; what the pieces are baked for.
    pub scale: u32,
    images: HashMap<String, Handle<Image>>,
    /// Each piece's key by its image, for the rules that hold every node
    /// drawing it ([`hold_slice_minimums`]).
    keys: HashMap<AssetId<Image>, String>,
    sources: Vec<Source>,
    pub font: KitFont,
    /// The body face, VT323 (OFL), installed as the default font so every
    /// `Text` reads in it.
    pub body: Handle<Font>,
}

impl UiKit {
    /// A piece's image by its `slices.json` key (`oak/` for oak, `rock/` +
    /// panel name for a rock panel).
    pub fn image(&self, key: &str) -> Handle<Image> {
        self.images
            .get(key)
            .cloned()
            .unwrap_or_else(|| panic!("the UI kit has no {key}"))
    }

    /// The key of the piece an image draws, if it is one of the kit's.
    pub fn key_of(&self, image: AssetId<Image>) -> Option<&str> {
        self.keys.get(&image).map(String::as_str)
    }

    /// Where `set`'s frame's face starts, native px (`slices.json`).
    pub fn inset(&self, set: Set) -> f32 {
        self.slices.piece(&set.key("frame")).inset.unwrap_or(0) as f32
    }

    /// A framed panel's padding: the frame's content inset plus one spacing
    /// step, on every side, so no line touches the moulding (`ui-cleanup`
    /// design 1.3). Set here and nowhere else.
    pub fn panel_padding(&self, set: Set) -> UiRect {
        UiRect::all(px(self.inset(set) + S1))
    }

    /// A piece of `set` drawn whole, stretched to its node (an unsliced
    /// piece: a slot, a knob, a checkbox).
    pub fn whole(&self, set: Set, piece: &str) -> ImageNode {
        ImageNode::new(self.image(&set.key(piece))).with_mode(NodeImageMode::Stretch)
    }

    /// A 9-slice of `set`'s `piece`, its corners fixed at their native size
    /// at every UI scale and its sides and centre stretched (spec delta,
    /// "Panels are 9-slice pieces with finished corners").
    pub fn nine(&self, set: Set, piece: &str) -> ImageNode {
        let key = set.key(piece);
        ImageNode::new(self.image(&key)).with_mode(self.slicer(&key))
    }

    /// The slicer of a piece at the kit's current scale.
    pub fn slicer(&self, key: &str) -> NodeImageMode {
        let piece = self.slices.piece(key);
        let [top, right, bottom, left] = piece.slice.unwrap_or([0; 4]);
        let mut slicer = slicer_at([top, right, bottom, left], self.scale);
        if piece.tile_sides {
            // One texel a screen pixel: a period of the strip's own length.
            slicer.sides_scale_mode = SliceScaleMode::Tile { stretch_value: 1.0 };
        }
        NodeImageMode::Sliced(slicer)
    }

    /// The baked rock of an in-play panel, at exactly that panel's size: no
    /// tiled rim, no repeated lip shadow (spec delta, "A rock frame never
    /// shows a repeat").
    pub fn rock(&self, panel: &str) -> (ImageNode, (u32, u32)) {
        let size = self.slices.rock_panels[panel];
        (
            ImageNode::new(self.image(&format!("rock/{panel}"))).with_mode(NodeImageMode::Stretch),
            size,
        )
    }

    /// Bake every piece for `scale` screen pixels a native pixel, into the
    /// handles the nodes already hold.
    fn bake(&mut self, images: &mut Assets<Image>, scale: u32) {
        for source in &self.sources {
            let image = bake(
                &source.pixels,
                source.per_native,
                scale,
                source.hollow,
                source.trim,
            );
            let _ = images.insert(&source.handle, image);
        }
        self.scale = scale;
    }
}

/// A slicer whose margins are `margins` native pixels on a piece baked at
/// `scale` texels a native pixel. The corner's own scale is capped at one
/// over that, so a corner is always its native size in UI units (and so
/// `margin * UiScale` screen pixels) however large the node: Bevy otherwise
/// grows the corners with the node until the texture's own size.
pub fn slicer_at([top, right, bottom, left]: [u32; 4], scale: u32) -> TextureSlicer {
    let s = scale as f32;
    TextureSlicer {
        border: BorderRect {
            min_inset: Vec2::new(left as f32 * s, top as f32 * s),
            max_inset: Vec2::new(right as f32 * s, bottom as f32 * s),
        },
        center_scale_mode: SliceScaleMode::Stretch,
        sides_scale_mode: SliceScaleMode::Stretch,
        max_corner_scale: 1.0 / s,
    }
}

/// A smooth render resampled to `scale` texels a native pixel, sampled
/// linear (the owner's UI exception). Premultiplied while it is filtered, so
/// the transparent margin does not darken the edge. With `trim`, the
/// outermost native pixel is cleared after: the Blender render's slate
/// background ring round every sliced piece, which a stretched side drew as a
/// line the length of every panel (`ui-cleanup` design 1.2 A).
pub fn bake(
    pixels: &RgbaImage,
    per_native: u32,
    scale: u32,
    hollow: Option<[u32; 4]>,
    trim: bool,
) -> Image {
    let (w, h) = (
        pixels.width() / per_native * scale,
        pixels.height() / per_native * scale,
    );
    let mut out = if scale == per_native {
        pixels.clone()
    } else {
        let premul: ImageBuffer<Rgba<f32>, Vec<f32>> =
            ImageBuffer::from_fn(pixels.width(), pixels.height(), |x, y| {
                let [r, g, b, a] = pixels.get_pixel(x, y).0.map(|c| c as f32 / 255.0);
                Rgba([r * a, g * a, b * a, a])
            });
        let small = image::imageops::resize(
            &premul,
            w.max(1),
            h.max(1),
            image::imageops::FilterType::CatmullRom,
        );
        ImageBuffer::from_fn(small.width(), small.height(), |x, y| {
            let [r, g, b, a] = small.get_pixel(x, y).0;
            let a = a.clamp(0.0, 1.0);
            let un = |c: f32| {
                if a > 1e-4 {
                    (c / a).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            };
            Rgba([
                (un(r) * 255.0).round() as u8,
                (un(g) * 255.0).round() as u8,
                (un(b) * 255.0).round() as u8,
                (a * 255.0).round() as u8,
            ])
        })
    };
    if trim {
        let (w, h) = (out.width(), out.height());
        for y in 0..h {
            for x in 0..w {
                if x < scale || y < scale || x + scale >= w || y + scale >= h {
                    out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                }
            }
        }
    }
    if let Some([top, right, bottom, left]) = hollow {
        let (x0, y0) = (left * scale, top * scale);
        let (x1, y1) = (
            out.width().saturating_sub(right * scale),
            out.height().saturating_sub(bottom * scale),
        );
        for y in y0..y1 {
            for x in x0..x1 {
                out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
            }
        }
    }
    let mut image = Image::from_dynamic(
        image::DynamicImage::ImageRgba8(out),
        true,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    image
}

/// A PNG decoded now, as RGBA.
fn decode(path: &Path) -> RgbaImage {
    image::open(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .to_rgba8()
}

/// The kit font's sheet as an image sampled nearest (pixel art, whole texels).
pub fn font_image(pixels: RgbaImage) -> Image {
    let mut image = Image::from_dynamic(
        image::DynamicImage::ImageRgba8(pixels),
        true,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// The font's atlas layout, each glyph's character and width in atlas order,
/// and its height, spacing and space advance.
pub type FontTable = (TextureAtlasLayout, Vec<(char, u32)>, [u32; 3]);

/// The kit font's glyph table from `kit-font.json`.
pub fn font_layout(json: &str) -> Result<FontTable, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let height = v["height"].as_u64().ok_or("height")? as u32;
    let spacing = v["spacing"].as_u64().ok_or("spacing")? as u32;
    let space = v["space"].as_u64().ok_or("space")? as u32;
    let glyphs = v["glyphs"].as_object().ok_or("glyphs")?;
    let width = glyphs
        .values()
        .filter_map(|g| Some(g["x"].as_u64()? + g["w"].as_u64()?))
        .max()
        .unwrap_or(1) as u32;
    let mut layout = TextureAtlasLayout::new_empty(UVec2::new(width, height));
    let mut order = Vec::new();
    let mut names: Vec<_> = glyphs.iter().collect();
    names.sort_by(|a, b| a.0.cmp(b.0));
    for (name, g) in names {
        let Some(c) = name.chars().next().filter(|_| name.chars().count() == 1) else {
            continue;
        };
        let x = g["x"].as_u64().ok_or("x")? as u32;
        let w = g["w"].as_u64().ok_or("w")? as u32;
        layout.add_texture(URect::new(x, 0, x + w, height));
        order.push((c, w));
    }
    Ok((layout, order, [height, spacing, space]))
}

/// Load the kit into the world: decode every piece and bake it for the
/// window's scale, build the font atlas, install VT323 as the default font,
/// and set `UiScale`. Idempotent.
pub fn install(world: &mut World) {
    if world.contains_resource::<UiKit>() {
        return;
    }
    let dir = assets_dir();
    let slices = Slices::load();
    let (physical_h, factor) = primary_height(world);
    let scale = ui_scale_for(physical_h);
    let mut sources = Vec::new();
    let mut images_by_key = HashMap::new();
    let mut add = |key: String, path: PathBuf, per_native: u32, hollow: Option<[u32; 4]>| {
        let pixels = Arc::new(decode(&path));
        let trim = slices.pieces.get(&key).is_some_and(|p| p.slice.is_some());
        sources.push((key, pixels, per_native, hollow, trim));
    };
    for name in STONE {
        let hollow = (name == "map-frame")
            .then(|| slices.piece(name).slice)
            .flatten();
        add(
            name.to_string(),
            dir.join(format!("ui/stone/{name}.png")),
            slices.render_px,
            hollow,
        );
    }
    for name in OAK {
        add(
            format!("oak/{name}"),
            dir.join(format!("ui/oak/{name}.png")),
            slices.render_px,
            None,
        );
    }
    for name in ROCKS {
        let (w, h) = slices.rock_panels[name];
        add(
            format!("rock/{name}"),
            dir.join(format!("ui/rock/rock-{w}x{h}.png")),
            slices.rock_px,
            None,
        );
    }
    let mut kept = Vec::new();
    let mut keys = HashMap::new();
    {
        let mut images = world.resource_mut::<Assets<Image>>();
        for (key, pixels, per_native, hollow, trim) in sources {
            let handle = images.add(bake(&pixels, per_native, scale, hollow, trim));
            keys.insert(handle.id(), key.clone());
            images_by_key.insert(key, handle.clone());
            kept.push(Source {
                handle,
                pixels,
                per_native,
                hollow,
                trim,
            });
        }
    }
    let font_json = std::fs::read_to_string(dir.join("fonts/kit-font.json"))
        .expect("assets/fonts/kit-font.json");
    let (layout, order, [height, spacing, space]) = font_layout(&font_json).expect("kit-font.json");
    let sheet = world
        .resource_mut::<Assets<Image>>()
        .add(font_image(decode(&dir.join("fonts/kit-font.png"))));
    let layout = world
        .resource_mut::<Assets<TextureAtlasLayout>>()
        .add(layout);
    let glyphs = order
        .into_iter()
        .enumerate()
        .map(|(i, (c, w))| (c, (i, w)))
        .collect();
    // VT323 in place of Bevy's default face: every `Text` the game has, and
    // every one it will have, reads in the body font without naming it.
    let body = Handle::<Font>::default();
    if let Some(mut fonts) = world.get_resource_mut::<Assets<Font>>() {
        let bytes = std::fs::read(dir.join("fonts/VT323-Regular.ttf"))
            .expect("assets/fonts/VT323-Regular.ttf");
        let font = Font::try_from_bytes(bytes).expect("VT323 parses");
        let _ = fonts.insert(AssetId::default(), font);
    }
    world.insert_resource(UiScale(scale as f32 / factor));
    world.insert_resource(UiKit {
        slices,
        scale,
        images: images_by_key,
        keys,
        sources: kept,
        font: KitFont {
            image: sheet,
            layout,
            glyphs,
            height,
            spacing,
            space,
        },
        body,
    });
    info!("UI_KIT scale={scale} window_height={physical_h}");
}

/// The kit in a bare app with no window and no renderer, for tests of the
/// screens that are built from it: the asset stores it fills, then
/// [`install`] (scale 2, as a 900 px window).
pub fn install_bare(app: &mut App) {
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<TextureAtlasLayout>>()
        .init_resource::<Assets<Font>>();
    install(app.world_mut());
}

/// The primary window's physical height and scale factor (900 and 1 before
/// there is one).
fn primary_height(world: &mut World) -> (u32, f32) {
    let mut q = world.query_filtered::<&Window, With<PrimaryWindow>>();
    q.iter(world).next().map_or((900, 1.0), |w| {
        (w.resolution.physical_height(), w.resolution.scale_factor())
    })
}

/// The UI scale follows the window: a whole number of screen pixels a native
/// pixel (spec delta, "The UI scale follows the window height on the
/// desktop"), the kit baked again when it moves a step.
#[allow(clippy::type_complexity)]
pub fn follow_window(
    windows: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    mut ui_scale: ResMut<UiScale>,
    mut kit: ResMut<UiKit>,
    mut images: ResMut<Assets<Image>>,
    mut pieces: Query<(Option<&KitPiece>, &mut ImageNode)>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let scale = ui_scale_for(window.resolution.physical_height());
    let want = scale as f32 / window.resolution.scale_factor();
    if (ui_scale.0 - want).abs() > 1e-4 {
        ui_scale.0 = want;
    }
    if scale != kit.scale {
        kit.bake(&mut images, scale);
        // Every 9-slice drawing a kit piece, marked or not: a panel spawned
        // with `nine` alone kept the old scale's margins on the new bake,
        // its corners and edges smeared across the wrong texels.
        for (piece, mut node) in &mut pieces {
            if !matches!(node.image_mode, NodeImageMode::Sliced(_)) {
                continue;
            }
            let key = piece
                .map(|p| p.0.clone())
                .or_else(|| kit.key_of(node.image.id()).map(str::to_string));
            if let Some(key) = key {
                node.image_mode = kit.slicer(&key);
            }
        }
        info!("UI_KIT rebaked scale={scale}");
    }
}

/// Marks a node drawing a kit piece by key, so a change of scale can give its
/// slicer the new margins.
#[derive(Component, Clone, Debug)]
pub struct KitPiece(pub String);

/// A lying kit piece stood on end (`ui-cleanup` design 12): drawn as a
/// child of an upright node, laid out as long as its parent is tall and
/// turned a quarter round its middle, so its own end caps cap the top and
/// bottom. A lying piece drawn straight into a tall node showed its long
/// side stretched into a flat box, and [`hold_slice_minimums`] widened the
/// node to the piece's length.
#[derive(Component, Clone, Debug)]
pub struct OnEnd;

/// `set`'s lying 9-slice `piece` on end, filling its parent: spawn it as
/// the parent's first child, so the parent's other children draw over it.
pub fn on_end(kit: &UiKit, set: Set, piece: &str) -> impl Bundle {
    (
        kit.nine(set, piece),
        KitPiece(set.key(piece)),
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
        UiTransform {
            rotation: Rot2::degrees(90.0),
            ..default()
        },
        OnEnd,
    )
}

/// Where a piece on end sits in a parent `size` (native px): its layout box
/// (left, top, width, height) before the quarter turn, centred on the
/// parent's, so after the turn it covers the parent exactly.
pub fn on_end_box(size: Vec2) -> (f32, f32, f32, f32) {
    (
        (size.x - size.y) / 2.0,
        (size.y - size.x) / 2.0,
        size.y,
        size.x,
    )
}

/// Keep every piece on end the length of its parent.
pub fn stand_on_end(
    parents: Query<&ComputedNode>,
    mut ends: Query<(&ChildOf, &mut Node), With<OnEnd>>,
) {
    for (parent, mut node) in &mut ends {
        let Ok(computed) = parents.get(parent.parent()) else {
            continue;
        };
        let (left, top, width, height) =
            on_end_box(computed.size() * computed.inverse_scale_factor());
        let want = (px(left), px(top), px(width), px(height));
        if (node.left, node.top, node.width, node.height) != want
            || node.min_width != Val::Auto
            || node.min_height != Val::Auto
        {
            node.left = want.0;
            node.top = want.1;
            node.width = want.2;
            node.height = want.3;
            // A short parent holds no minimum of the lying piece's length.
            node.min_width = Val::Auto;
            node.min_height = Val::Auto;
        }
    }
}

/// A key's stone glyph (owner, 2026-11-16: "make some stone button glyphs
/// ... to go with the controls prompt"): the kit's own stone button, 9-sliced
/// to the key's name and with it carved in, as a stone plaque's label is.
/// The interact prompt and a boat's panel draw every key this way.
///
/// Drawn from the kit's `key` piece at its own 16 x 16, grown along x in
/// whole native px with the name, never a wide plaque squeezed small
/// (`ui-cleanup` design 1.2 B, 4.5).
pub fn key_cap(
    parent: &mut ChildSpawnerCommands,
    kit: &UiKit,
    label: Localized,
    extra: impl Bundle,
) {
    key_cap_in(parent, kit, Set::Stone, label, extra);
}

/// [`key_cap`] of either set: oak on the timber menus (the Input page).
pub fn key_cap_in(
    parent: &mut ChildSpawnerCommands,
    kit: &UiKit,
    set: Set,
    label: Localized,
    extra: impl Bundle,
) {
    parent.spawn(key_cap_node(kit, set)).with_children(|cap| {
        cap.spawn((key_cap_label(set, label), extra));
    });
}

/// A key cap's node: the `key` piece at its native height.
pub fn key_cap_node(kit: &UiKit, set: Set) -> impl Bundle {
    (
        kit.nine(set, "key"),
        KitPiece(set.key("key")),
        Node {
            min_width: px(KEY_CAP),
            height: px(KEY_CAP),
            padding: UiRect::new(px(4), px(3), px(4), px(0)),
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..default()
        },
    )
}

/// A key cap's name: chalk on stone, cut dark in oak.
pub fn key_cap_label(set: Set, label: Localized) -> KitText {
    match set {
        Set::Stone => KitText::new(label, LABEL).shadow(WELL),
        Set::Oak => KitText::new(label, OAK_LABEL),
    }
}

/// A key glyph's side, native px: the `key` piece's.
pub const KEY_CAP: f32 = 16.0;

/// The square close's side, native px: its piece's (`close-idle`).
pub const CLOSE: f32 = 16.0;

/// The one close button (`ui-cleanup` design 1.1): a square stone or oak
/// plaque of its own size with the kit's close icon inlaid, in its idle,
/// hovered, pressed and disabled states, standing where `at` puts it
/// ([`close_corner`] on a panel). The caller adds what it does.
pub fn close_button(kit: &UiKit, set: Set, at: Node) -> impl Bundle {
    (
        Button,
        kit.whole(set, "close-idle"),
        KitPiece(set.key("close-idle")),
        Plaque {
            close: true,
            ..Plaque::new(set)
        },
        Tooltip(tr("menu.close")),
        Node {
            width: px(CLOSE),
            height: px(CLOSE),
            flex_shrink: 0.0,
            ..at
        },
    )
}

/// How far a panel's close stands out past the frame's top and right edges,
/// native px: it sits on the frame's corner (`ui-cleanup` design 12).
pub const CLOSE_OUT: f32 = 1.0;

/// Where a panel's close stands: on the frame's top-right corner, over the
/// moulding, standing [`CLOSE_OUT`] past its edges (owner, 2026-12-05: "Why
/// not just put the x on the corner?"; `ui-cleanup` design 12).
pub fn close_corner(_kit: &UiKit, _set: Set) -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: px(-CLOSE_OUT),
        right: px(-CLOSE_OUT),
        width: px(CLOSE),
        height: px(CLOSE),
        ..default()
    }
}

// ---------------------------------------------------------------- kit text

/// A line in the kit's pixel font: titles, plaque and tab labels, section
/// labels, compass letters and key caps (spec delta, "Labels are drawn in the
/// kit's pixel font"). Each glyph is an image node of whole texels at the UI
/// scale, sampled nearest; `size` multiplies it (2 for a big title).
///
/// Its words are a [`Localized`] (`localization` design 2), made by `tr`,
/// `tr_with` or `Localized::verbatim`, so a raw literal does not compile.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Node)]
pub struct KitText {
    pub text: Localized,
    pub colour: Color,
    /// A one-pixel shadow under the letters, as carved.
    pub shadow: Option<Color>,
    /// The shadow drawn all round the letters, a one-pixel outline, for a
    /// count laid over an icon.
    pub outline: bool,
    pub size: u32,
    /// Wrap at this width, native px: lines break at spaces, and a word too
    /// long for a line is cut with an ellipsis (`ui-cleanup` design 1.3).
    pub wrap: Option<f32>,
    /// Only the first this many characters drawn, the rest laid out and
    /// clear: a line typed out (`intro-cutscene` design 30). Changing it
    /// recolours the glyphs and never builds them again, so the words do
    /// not blink or move while they type. `None` draws them all.
    pub typed: Option<usize>,
}

impl KitText {
    pub fn new(text: Localized, colour: Color) -> Self {
        Self {
            text,
            colour,
            shadow: None,
            outline: false,
            size: 1,
            wrap: None,
            typed: None,
        }
    }

    /// Wrap at `width` native px.
    pub fn wrap(mut self, width: f32) -> Self {
        self.wrap = Some(width);
        self
    }

    /// Draw only the first `n` characters ([`KitText::typed`]).
    pub fn typed(mut self, n: usize) -> Self {
        self.typed = Some(n);
        self
    }

    /// Whether the character at `index` is drawn.
    fn shows(&self, index: usize) -> bool {
        self.typed.is_none_or(|n| index < n)
    }

    /// A one-pixel outline all round in `colour` (the slot counts).
    pub fn outline(mut self, colour: Color) -> Self {
        self.shadow = Some(colour);
        self.outline = true;
        self
    }

    pub fn shadow(mut self, shadow: Color) -> Self {
        self.shadow = Some(shadow);
        self
    }

    pub fn size(mut self, size: u32) -> Self {
        self.size = size.max(1);
        self
    }
}

/// What a `KitText` was last built as.
#[derive(Component)]
pub struct KitTextBuilt {
    text: String,
    shadow: bool,
    outline: bool,
    size: u32,
    wrap: Option<f32>,
}

/// `text` broken into lines no wider than `width` native px in `font` at
/// `size`: at spaces, and a word wider than a line cut to fit with "...".
pub fn wrap_words(font: &KitFont, text: &str, width: f32, size: u32) -> Vec<String> {
    let s = size.max(1) as f32;
    let fits = |line: &str| font.width(line) as f32 * s <= width;
    let cut = |word: &str| {
        let mut out = String::new();
        for c in word.chars() {
            let next = format!("{out}{c}...");
            if !fits(&next) {
                break;
            }
            out.push(c);
        }
        format!("{out}...")
    };
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        let word = if fits(word) {
            word.to_string()
        } else {
            cut(word)
        };
        let joined = if line.is_empty() {
            word.clone()
        } else {
            format!("{line} {word}")
        };
        if fits(&joined) || line.is_empty() {
            line = joined;
        } else {
            lines.push(std::mem::replace(&mut line, word));
        }
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

/// One glyph's foreground (or shadow) node.
#[derive(Component)]
pub struct KitGlyph {
    shadow: bool,
    /// Its character's place in the text.
    index: usize,
}

/// Build a `KitText`'s glyphs when its words change, and recolour them when
/// only its colour does (the compass fades its letters every frame).
#[allow(clippy::type_complexity)]
pub fn draw_kit_text(
    mut commands: Commands,
    kit: Option<Res<UiKit>>,
    mut texts: Query<
        (
            Entity,
            &KitText,
            &mut Node,
            Option<&KitTextBuilt>,
            Option<&Children>,
        ),
        Changed<KitText>,
    >,
    mut glyphs: Query<(&KitGlyph, &mut ImageNode)>,
    holders: Query<&Children, Without<KitText>>,
) {
    let Some(kit) = kit else {
        return;
    };
    let font = &kit.font;
    for (entity, text, mut node, built, children) in &mut texts {
        let same = built.is_some_and(|b| {
            b.text == text.text.as_str()
                && b.shadow == text.shadow.is_some()
                && b.outline == text.outline
                && b.size == text.size
                && b.wrap == text.wrap
        });
        if same {
            // Only the colour moved: every glyph below, a line or two down.
            let mut stack: Vec<Entity> = children.into_iter().flatten().copied().collect();
            while let Some(e) = stack.pop() {
                if let Ok((glyph, mut image)) = glyphs.get_mut(e) {
                    let want = if !text.shows(glyph.index) {
                        Color::NONE
                    } else if glyph.shadow {
                        text.shadow.unwrap_or(Color::NONE)
                    } else {
                        text.colour
                    };
                    if image.color != want {
                        image.color = want;
                    }
                    continue;
                }
                stack.extend(holders.get(e).into_iter().flatten().copied());
            }
            continue;
        }
        let s = text.size as f32;
        let tall = (font.height + u32::from(text.shadow.is_some() && !text.outline)) as f32 * s;
        let lines = match text.wrap {
            Some(width) => wrap_words(font, text.text.as_str(), width, text.size),
            None => vec![text.text.to_string()],
        };
        node.flex_shrink = 0.0;
        if lines.len() > 1 {
            node.flex_direction = FlexDirection::Column;
            node.row_gap = px(s);
            node.column_gap = px(0);
            node.height = Val::Auto;
        } else {
            node.flex_direction = FlexDirection::Row;
            node.column_gap = px(font.spacing as f32 * s);
            node.height = px(tall);
        }
        commands.entity(entity).despawn_related::<Children>();
        commands.entity(entity).insert(KitTextBuilt {
            text: text.text.to_string(),
            shadow: text.shadow.is_some(),
            outline: text.outline,
            size: text.size,
            wrap: text.wrap,
        });
        commands.entity(entity).with_children(|parent| {
            if lines.len() > 1 {
                // Each line's first character's place in the text, so a
                // typed line types across its wrap.
                let mut at = 0;
                for line in &lines {
                    parent
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: px(font.spacing as f32 * s),
                            height: px(tall),
                            flex_shrink: 0.0,
                            ..default()
                        })
                        .with_children(|row| glyph_row(row, font, line, at, text, tall));
                    at += line.chars().count() + 1;
                }
            } else {
                glyph_row(parent, font, &lines[0], 0, text, tall);
            }
        });
    }
}

/// One line's glyph cells into `row`.
fn glyph_row(
    row: &mut ChildSpawnerCommands,
    font: &KitFont,
    line: &str,
    first: usize,
    text: &KitText,
    tall: f32,
) {
    let s = text.size as f32;
    for (k, c) in line.chars().enumerate() {
        let at = first + k;
        let shown = text.shows(at);
        if c == ' ' {
            // A space is its own advance, less the gap either side.
            let w = (font.space as f32 - font.spacing as f32).max(0.0) * s;
            row.spawn(Node {
                width: px(w),
                height: px(tall),
                ..default()
            });
            continue;
        }
        let Some((index, w)) = font.glyph(c) else {
            continue;
        };
        let atlas = || TextureAtlas {
            layout: font.layout.clone(),
            index,
        };
        let leaf = |left: f32, top: f32| Node {
            position_type: PositionType::Absolute,
            left: px(left),
            top: px(top),
            width: px(w as f32 * s),
            height: px(font.height as f32 * s),
            ..default()
        };
        row.spawn(Node {
            width: px(w as f32 * s),
            height: px(tall),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|cell| {
            if let Some(shadow) = text.shadow {
                let offsets: &[(f32, f32)] = if text.outline {
                    &[(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)]
                } else {
                    &[(0.0, 1.0)]
                };
                for (dx, dy) in offsets {
                    cell.spawn((
                        ImageNode::from_atlas_image(font.image.clone(), atlas())
                            .with_color(if shown { shadow } else { Color::NONE }),
                        leaf(dx * s, dy * s),
                        KitGlyph {
                            shadow: true,
                            index: at,
                        },
                    ));
                }
            }
            cell.spawn((
                ImageNode::from_atlas_image(font.image.clone(), atlas()).with_color(if shown {
                    text.colour
                } else {
                    Color::NONE
                }),
                leaf(0.0, 0.0),
                KitGlyph {
                    shadow: false,
                    index: at,
                },
            ));
        });
    }
}

// ---------------------------------------------------------------- plaques

/// A plaque (a button) of `set`: the idle, hover, pressed, disabled and
/// focus pieces swap as its `Interaction` and this state change.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plaque {
    pub set: Set,
    /// Drawn with the rune cut round it: the default choice of a menu.
    pub focus: bool,
    /// Drawn dead: it does nothing.
    pub disabled: bool,
    /// Held down: an on toggle, the open overlay, the chosen value.
    pub latched: bool,
    /// The square close (`close-*`), not a wide plaque.
    pub close: bool,
}

impl Plaque {
    pub fn new(set: Set) -> Self {
        Self {
            set,
            focus: false,
            disabled: false,
            latched: false,
            close: false,
        }
    }

    /// The piece for this plaque in `interaction`.
    pub fn piece(&self, interaction: Interaction) -> &'static str {
        if self.close {
            return if self.disabled {
                "close-disabled"
            } else if self.latched || interaction == Interaction::Pressed {
                "close-pressed"
            } else if interaction == Interaction::Hovered {
                "close-hover"
            } else {
                "close-idle"
            };
        }
        if self.disabled {
            "button-disabled"
        } else if self.latched || interaction == Interaction::Pressed {
            "button-pressed"
        } else if interaction == Interaction::Hovered {
            "button-hover"
        } else if self.focus {
            "button-focus"
        } else {
            "button-idle"
        }
    }
}

/// A clickable slot (a builder's cell, a palette well): the kit's slot in
/// its idle, hovered, selected and disabled pieces, never a bare button
/// painted with a highlight of its own (`ui-cleanup` design 4.8).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotState {
    pub selected: bool,
    pub disabled: bool,
}

impl SlotState {
    /// The slot piece for this state in `interaction`.
    pub fn piece(&self, interaction: Interaction) -> &'static str {
        if self.disabled {
            "slot-disabled"
        } else if self.selected {
            "slot-selected"
        } else if interaction != Interaction::None {
            "slot-hover"
        } else {
            "slot-idle"
        }
    }
}

/// The bundle of a clickable slot: a button on the idle slot, its state.
pub fn slot_button(kit: &UiKit) -> impl Bundle {
    (
        Button,
        kit.whole(Set::Stone, "slot-idle"),
        KitPiece("slot-idle".into()),
        SlotState::default(),
    )
}

/// Repaint a slot whose interaction or state changed.
#[allow(clippy::type_complexity)]
pub fn paint_slots(
    kit: Option<Res<UiKit>>,
    mut slots: Query<
        (&Interaction, &SlotState, &mut ImageNode, &mut KitPiece),
        Or<(Changed<Interaction>, Changed<SlotState>)>,
    >,
) {
    let Some(kit) = kit else {
        return;
    };
    for (interaction, state, mut image, mut piece) in &mut slots {
        let key = state.piece(*interaction);
        if piece.0 != key {
            image.image = kit.image(key);
            piece.0 = key.to_string();
        }
    }
}

/// The label inside a plaque, which sinks a pixel when it is pressed.
#[derive(Component)]
pub struct PlaqueLabel;

/// The bundle of a plaque node: a button, its 9-slice and its state. The
/// caller adds the label (`plaque_label`) and whatever it acts on.
pub fn plaque(kit: &UiKit, set: Set, min_width: f32) -> impl Bundle {
    (
        Button,
        kit.nine(set, "button-idle"),
        KitPiece(set.key("button-idle")),
        Plaque::new(set),
        Node {
            min_width: px(min_width),
            height: px(22),
            padding: UiRect::new(px(10), px(10), px(8), px(0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::FlexStart,
            flex_shrink: 0.0,
            ..default()
        },
    )
}

/// A plaque's label: chalk inlaid in stone, cut dark in oak (design 4).
pub fn plaque_label(set: Set, text: Localized) -> impl Bundle {
    let words = match set {
        Set::Stone => KitText::new(text, LABEL).shadow(WELL),
        Set::Oak => KitText::new(text, OAK_LABEL),
    };
    (words, PlaqueLabel)
}

/// Repaint a plaque whose interaction or state changed.
#[allow(clippy::type_complexity)]
pub fn paint_plaques(
    kit: Option<Res<UiKit>>,
    mut plaques: Query<
        (
            &Interaction,
            &Plaque,
            &mut ImageNode,
            &mut KitPiece,
            &Children,
        ),
        Or<(Changed<Interaction>, Changed<Plaque>)>,
    >,
    mut labels: Query<(&mut Node, &mut KitText), With<PlaqueLabel>>,
) {
    let Some(kit) = kit else {
        return;
    };
    for (interaction, plaque, mut image, mut piece, children) in &mut plaques {
        let key = plaque.set.key(plaque.piece(*interaction));
        if piece.0 != key {
            image.image = kit.image(&key);
            // A plaque's states can tile or stretch their sides differently.
            if matches!(image.image_mode, NodeImageMode::Sliced(_)) {
                image.image_mode = kit.slicer(&key);
            }
            piece.0 = key;
        }
        let sunk = plaque.latched || *interaction == Interaction::Pressed;
        for child in children.iter() {
            if let Ok((mut node, mut text)) = labels.get_mut(child) {
                let top = px(if sunk && !plaque.disabled { 1.0 } else { 0.0 });
                if node.top != top {
                    node.top = top;
                }
                let colour = match (plaque.set, plaque.disabled) {
                    (_, true) => LABEL_DIM,
                    (Set::Stone, false) => LABEL,
                    (Set::Oak, false) => OAK_LABEL,
                };
                if text.colour != colour {
                    text.colour = colour;
                }
            }
        }
    }
}

/// No 9-slice is drawn smaller than its piece (`ui-cleanup` design 1.2 B):
/// Bevy shrinks a slice's corners below native for a node under the piece's
/// size, so every node drawing a sliced kit piece is held at least that big.
/// A node that must be smaller draws a piece of its own size (the close, the
/// key cap).
#[allow(clippy::type_complexity)]
pub fn hold_slice_minimums(
    kit: Option<Res<UiKit>>,
    mut nodes: Query<(&ImageNode, &mut Node), Or<(Changed<ImageNode>, Added<Node>)>>,
) {
    let Some(kit) = kit else {
        return;
    };
    for (image, mut node) in &mut nodes {
        if !matches!(image.image_mode, NodeImageMode::Sliced(_)) {
            continue;
        }
        let Some(piece) = kit.key_of(image.image.id()).map(|k| kit.slices.piece(k)) else {
            continue;
        };
        if piece.slice.is_none() {
            continue;
        }
        let raise = |v: Val, to: u32| match v {
            Val::Px(n) if n >= to as f32 => None,
            Val::Px(_) | Val::Auto => Some(px(to)),
            _ => None,
        };
        if let Some(v) = raise(node.min_width, piece.w) {
            node.min_width = v;
        }
        if let Some(v) = raise(node.min_height, piece.h) {
            node.min_height = v;
        }
    }
}

/// What the kit shows beside the pointer while it is over this node (which
/// needs an `Interaction`): an item's name and count, what is in hand. Empty
/// shows nothing. Shown only while a menu holds the pointer: in play there
/// is no cursor to show it by.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct Tooltip(pub Localized);

/// The one tooltip: a stone `tooltip` piece over every panel.
#[derive(Component)]
pub struct TooltipBox;

/// The tooltip's words.
#[derive(Component)]
pub struct TooltipWords;

/// The gap between a tooltip and its node, and its least distance from the
/// window's edge, native px.
const TOOLTIP_GAP: f32 = 3.0;

/// Spawn the tooltip, hidden.
pub fn spawn_tooltip(mut commands: Commands, kit: Res<UiKit>) {
    commands
        .spawn((
            kit.nine(Set::Stone, "tooltip"),
            KitPiece("tooltip".into()),
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::new(px(6), px(6), px(3), px(3)),
                display: Display::None,
                ..default()
            },
            GlobalZIndex(40),
            TooltipBox,
        ))
        .with_children(|tip| {
            tip.spawn((
                Text::default(),
                TextFont {
                    font_size: 10.0,
                    ..default()
                },
                TextColor(TEXT),
                text_shadow(),
                TooltipWords,
            ));
        });
}

/// Where a tooltip `tip` (its size) goes for the hovered node `over`, in a
/// window `window`, all native px: above the node and centred on it, so it
/// never covers the node or the counts below and beside it, and below the
/// node only when there is no room above; clamped inside the window on every
/// side. Its top-left corner.
pub fn tooltip_at(over: Rect, tip: Vec2, window: Vec2) -> Vec2 {
    let edge = TOOLTIP_GAP;
    let left = (over.center().x - tip.x / 2.0).clamp(edge, (window.x - tip.x - edge).max(edge));
    let above = over.min.y - TOOLTIP_GAP - tip.y;
    let top = if above >= edge {
        above
    } else {
        over.max.y + TOOLTIP_GAP
    };
    Vec2::new(left, top.clamp(edge, (window.y - tip.y - edge).max(edge)))
}

/// Show the hovered node's tooltip over it, or none.
#[allow(clippy::type_complexity)]
pub fn show_tooltip(
    menu: Option<Res<crate::controls::MenuOpen>>,
    hovered: Query<(
        &Interaction,
        &Tooltip,
        &InheritedVisibility,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut boxes: Query<(&mut Node, &ComputedNode), (With<TooltipBox>, Without<Tooltip>)>,
    mut words: Query<&mut Text, With<TooltipWords>>,
) {
    let free = menu.is_some_and(|m| m.0);
    let over = hovered
        .iter()
        .find(|(i, tip, shown, ..)| **i != Interaction::None && !tip.0.is_empty() && shown.get())
        .map(|(_, tip, _, node, at)| {
            // Physical px to native px: the node's own inverse scale holds
            // the window's factor and the UI scale both.
            let k = node.inverse_scale_factor();
            let centre = at.translation * k;
            let half = node.size() * k / 2.0;
            (
                tip.0.to_string(),
                Rect::from_center_half_size(centre, half),
                k,
            )
        });
    let window = windows.single().ok().map(|w| w.physical_size().as_vec2());
    let (Some((text, rect, k)), Some(window), true) = (over, window, free) else {
        for (mut node, _) in &mut boxes {
            if node.display != Display::None {
                node.display = Display::None;
            }
        }
        return;
    };
    for (mut node, computed) in &mut boxes {
        let at = tooltip_at(rect, computed.size() * k, window * k);
        node.display = Display::Flex;
        node.left = px(at.x);
        node.top = px(at.y);
    }
    for mut words in &mut words {
        if words.0 != text {
            words.0 = text.clone();
        }
    }
}

/// Install the kit before the first frame and keep it following the window.
pub struct UiKitPlugin;

impl Plugin for UiKitPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<crate::locale::LocalePlugin>() {
            app.add_plugins(crate::locale::LocalePlugin);
        }
        app.add_systems(Startup, spawn_tooltip.run_if(resource_exists::<UiKit>))
            .add_systems(
                PostUpdate,
                (
                    follow_window,
                    paint_plaques,
                    paint_slots,
                    show_tooltip,
                    draw_kit_text,
                    hold_slice_minimums,
                    stand_on_end,
                )
                    .chain()
                    .before(UiSystems::Prepare)
                    .run_if(resource_exists::<UiKit>),
            );
    }

    fn finish(&self, app: &mut App) {
        install(app.world_mut());
    }
}

/// A drop-down's rules (`debug-mode` design 7): shut, or open with one
/// entry highlighted. The caller owns the entries, their nodes and which
/// one is chosen; this decides what a click or a key does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DropList {
    pub open: bool,
    /// The entry the keys are on.
    pub highlight: usize,
}

impl DropList {
    /// The button pressed: open on the chosen entry, or shut.
    pub fn toggle(&mut self, chosen: usize) {
        self.open = !self.open;
        self.highlight = chosen;
    }

    /// Shut, choosing nothing (Esc, a click off the list).
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Move the highlight `by` entries, held inside the `len` entries.
    pub fn step(&mut self, by: i32, len: usize) {
        if !self.open || len == 0 {
            return;
        }
        self.highlight = (self.highlight as i32 + by).clamp(0, len as i32 - 1) as usize;
    }

    /// Pick entry `at` of `len` (a click, or Enter on the highlight): it
    /// is the choice if it exists, and the list shuts either way.
    pub fn pick(&mut self, at: usize, len: usize) -> Option<usize> {
        let was = self.open;
        self.open = false;
        (was && at < len).then_some(at)
    }
}

#[cfg(test)]
mod tests {
    /// The drop-down opens on the chosen entry, steps inside its entries,
    /// picks and shuts; a shut list picks nothing.
    #[test]
    fn a_drop_list_opens_steps_and_picks() {
        let mut d = DropList::default();
        assert_eq!(d.pick(0, 3), None);
        d.toggle(2);
        assert!(d.open);
        assert_eq!(d.highlight, 2);
        d.step(1, 3);
        assert_eq!(d.highlight, 2);
        d.step(-5, 3);
        assert_eq!(d.highlight, 0);
        d.step(1, 3);
        assert_eq!(d.pick(d.highlight, 3), Some(1));
        assert!(!d.open);
        d.toggle(0);
        d.close();
        assert!(!d.open);
        d.toggle(0);
        d.toggle(0);
        assert!(!d.open);
        d.toggle(0);
        assert_eq!(d.pick(7, 3), None);
        assert!(!d.open);
    }

    use super::*;

    fn slices() -> Slices {
        Slices::load()
    }

    /// A typed line (`intro-cutscene` design 30): the glyphs are built once
    /// and typing only shows them, first to last, never building again.
    #[test]
    fn typing_shows_the_glyphs_without_building_them_again() {
        let mut app = App::new();
        install_bare(&mut app);
        app.add_systems(Update, draw_kit_text);
        let text = app
            .world_mut()
            .spawn(KitText::new(Localized::verbatim("Hi, you."), TEXT).typed(1))
            .id();
        app.update();
        let shown = |app: &mut App| {
            let world = app.world_mut();
            let mut q = world.query::<(Entity, &KitGlyph, &ImageNode)>();
            let mut v: Vec<(Entity, usize, bool)> = q
                .iter(world)
                .filter(|(_, g, _)| !g.shadow)
                .map(|(e, g, i)| (e, g.index, i.color.alpha() > 0.0))
                .collect();
            v.sort_by_key(|x| x.1);
            v
        };
        let first = shown(&mut app);
        // "Hi, you." is seven glyphs and a space
        assert_eq!(first.len(), 7);
        assert_eq!(
            first
                .iter()
                .filter(|g| g.2)
                .map(|g| g.1)
                .collect::<Vec<_>>(),
            vec![0]
        );
        for n in [3, 6, 8] {
            app.world_mut().get_mut::<KitText>(text).unwrap().typed = Some(n);
            app.update();
            let now = shown(&mut app);
            let lit: Vec<usize> = now.iter().filter(|g| g.2).map(|g| g.1).collect();
            let want: Vec<usize> = now.iter().map(|g| g.1).filter(|i| *i < n).collect();
            assert_eq!(lit, want, "typed {n}");
            // the same glyphs: nothing built again
            assert_eq!(
                now.iter().map(|g| g.0).collect::<Vec<_>>(),
                first.iter().map(|g| g.0).collect::<Vec<_>>()
            );
        }
    }

    /// Every piece the game's code names in `kit.nine`/`kit.whole` is in
    /// `slices.json`, so no screen panics building its panel (`image` panics
    /// on a missing name; the ship builder and hangar bench asked for
    /// `"slot"` and would have, `ui-cleanup` 0.1).
    #[test]
    fn every_piece_the_code_names_is_in_the_kit() {
        let s = slices();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![src];
        let mut missing = Vec::new();
        let mut seen = 0;
        while let Some(p) = files.pop() {
            if p.is_dir() {
                for e in std::fs::read_dir(&p).unwrap() {
                    files.push(e.unwrap().path());
                }
                continue;
            }
            if p.extension().is_none_or(|e| e != "rs") || p.ends_with("ui_kit.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap();
            for call in ["kit.nine(Set::", "kit.whole(Set::"] {
                for (i, _) in text.match_indices(call) {
                    let rest = &text[i + call.len()..];
                    let set = if rest.starts_with("Oak") {
                        Set::Oak
                    } else {
                        Set::Stone
                    };
                    let Some(q) = rest.find('"') else { continue };
                    if rest[..q].contains(')') {
                        continue; // a name from a variable, not a literal
                    }
                    let name = &rest[q + 1..];
                    let name = &name[..name.find('"').unwrap()];
                    seen += 1;
                    // In `slices.json`, and loaded: a name the lists miss
                    // panics at startup as surely as a missing one (the
                    // pump panel's `scroll-track`, `vehicle-yards` 17).
                    let loaded = match set {
                        Set::Stone => STONE.contains(&name),
                        Set::Oak => OAK.contains(&name),
                    };
                    if !s.pieces.contains_key(&set.key(name)) || !loaded {
                        missing.push(format!("{}: {}", p.display(), set.key(name)));
                    }
                }
            }
        }
        assert!(seen > 20, "found the calls ({seen})");
        assert!(missing.is_empty(), "pieces not in slices.json: {missing:?}");
    }

    /// No sliced piece keeps the render's background ring
    /// (`ui-cleanup` design 1.2 A, 5.1): after the bake its outermost native
    /// pixel is transparent at every UI scale, so no slate line runs round
    /// a lintel or a plaque. Measured first: before the trim it was opaque.
    #[test]
    fn no_sliced_piece_keeps_the_renders_background_ring() {
        let slices = slices();
        let dir = assets_dir();
        let mut checked = 0;
        for (set, names) in [(Set::Stone, &STONE[..]), (Set::Oak, &OAK[..])] {
            for name in names {
                let key = set.key(name);
                if slices.piece(&key).slice.is_none() {
                    continue;
                }
                let file = match set {
                    Set::Stone => format!("ui/stone/{name}.png"),
                    Set::Oak => format!("ui/oak/{name}.png"),
                };
                let pixels = decode(&dir.join(&file));
                for scale in [1, 2, 3, 4] {
                    let image = bake(&pixels, slices.render_px, scale, None, true);
                    let (w, h) = (image.width(), image.height());
                    for y in 0..h {
                        for x in 0..w {
                            if x < scale || y < scale || x + scale >= w || y + scale >= h {
                                let a = image.get_color_at(x, y).unwrap().alpha();
                                assert_eq!(a, 0.0, "{key} at {scale}: ({x},{y}) is opaque");
                            }
                        }
                    }
                }
                checked += 1;
            }
        }
        assert!(checked >= 15, "{checked} sliced pieces");
        // The ring was there to trim.
        let lintel = decode(&dir.join("ui/stone/lintel.png"));
        let raw = bake(&lintel, slices.render_px, 2, None, false);
        assert!(raw.get_color_at(0, 16).unwrap().alpha() > 0.9);
    }

    /// The close and the key cap are pieces of their own 16 x 16, never a
    /// wide plaque squeezed (`ui-cleanup` design 1.1, 1.2 B): their rims are
    /// native at every size they are drawn, and the close has every state.
    #[test]
    fn the_close_and_the_key_are_pieces_of_their_own_size() {
        let slices = slices();
        for set in [Set::Stone, Set::Oak] {
            for state in [
                "close-idle",
                "close-hover",
                "close-pressed",
                "close-disabled",
            ] {
                let p = slices.piece(&set.key(state));
                assert_eq!((p.w, p.h), (CLOSE as u32, CLOSE as u32), "{state}");
                assert_eq!(p.slice, None, "the close is drawn whole");
            }
            let key = slices.piece(&set.key("key"));
            assert_eq!((key.w, key.h), (KEY_CAP as u32, KEY_CAP as u32));
            assert!(key.slice.is_some(), "the key cap grows with its name");
        }
        let mut close = Plaque {
            close: true,
            ..Plaque::new(Set::Stone)
        };
        assert_eq!(close.piece(Interaction::None), "close-idle");
        assert_eq!(close.piece(Interaction::Hovered), "close-hover");
        assert_eq!(close.piece(Interaction::Pressed), "close-pressed");
        close.disabled = true;
        assert_eq!(close.piece(Interaction::Pressed), "close-disabled");
    }

    /// A piece whose side strips carry detail tiles them at one texel a
    /// screen pixel; a plain one stretches (`ui-cleanup` design 1.2 C).
    #[test]
    fn detailed_sides_tile_and_plain_sides_stretch() {
        let mut app = App::new();
        install_bare(&mut app);
        let kit = app.world().resource::<UiKit>();
        let mode = |key: &str| match kit.slicer(key) {
            NodeImageMode::Sliced(s) => s.sides_scale_mode,
            _ => unreachable!(),
        };
        for key in ["frame", "lintel", "map-frame", "button-hover"] {
            assert!(kit.slices.piece(key).tile_sides, "{key}");
            assert_eq!(
                mode(key),
                SliceScaleMode::Tile { stretch_value: 1.0 },
                "{key}"
            );
        }
        for key in ["button-idle", "tooltip", "key"] {
            assert_eq!(mode(key), SliceScaleMode::Stretch, "{key}");
        }
    }

    /// No node draws a 9-slice smaller than its piece (`ui-cleanup` design
    /// 1.2 B, 5.2): a squeezed node is held at the piece's native size, so
    /// its corners are never shrunk below native.
    #[test]
    fn no_slice_is_drawn_smaller_than_its_piece() {
        let mut app = App::new();
        install_bare(&mut app);
        app.add_systems(Update, hold_slice_minimums);
        let (plaque, frame, close) = {
            let kit = app.world().resource::<UiKit>();
            (
                kit.nine(Set::Stone, "button-idle"),
                kit.nine(Set::Oak, "frame"),
                kit.whole(Set::Stone, "close-idle"),
            )
        };
        let squeezed = app
            .world_mut()
            .spawn((
                plaque,
                Node {
                    width: px(18),
                    height: px(18),
                    ..default()
                },
            ))
            .id();
        let grown = app.world_mut().spawn((frame, Node::default())).id();
        let roomy = app
            .world_mut()
            .spawn((
                close,
                Node {
                    width: px(16),
                    height: px(16),
                    ..default()
                },
            ))
            .id();
        app.update();
        let node = |e| app.world().get::<Node>(e).unwrap().clone();
        assert_eq!(
            (node(squeezed).min_width, node(squeezed).min_height),
            (px(48), px(22))
        );
        assert_eq!(
            (node(grown).min_width, node(grown).min_height),
            (px(48), px(48))
        );
        // A whole piece is its own size already: left alone.
        assert_eq!(node(roomy).min_width, Val::Auto);
    }

    /// A frame's content inset comes from `slices.json`, and a panel pads by
    /// it plus one step (`ui-cleanup` design 1.3).
    #[test]
    fn a_panel_pads_by_its_frames_inset_and_a_step() {
        let slices = slices();
        assert_eq!(slices.piece("frame").inset, Some(13));
        assert_eq!(slices.piece("oak/frame").inset, Some(13));
        let mut app = App::new();
        install_bare(&mut app);
        let kit = app.world().resource::<UiKit>();
        assert_eq!(kit.panel_padding(Set::Stone), UiRect::all(px(15)));
        assert_eq!(kit.panel_padding(Set::Oak), UiRect::all(px(15)));
    }

    /// Kit text wraps at a width by words, and a word too long for a line is
    /// cut with an ellipsis inside it (`ui-cleanup` design 1.3).
    #[test]
    fn kit_text_wraps_by_words() {
        let mut app = App::new();
        install_bare(&mut app);
        let font = app.world().resource::<UiKit>().font.clone();
        let line = "TAKE A PARCEL TO NORTHBROOK";
        let full = font.width(line) as f32;
        assert_eq!(wrap_words(&font, line, full, 1), vec![line.to_string()]);
        let lines = wrap_words(&font, line, full - 1.0, 1);
        assert_eq!(
            lines,
            vec!["TAKE A PARCEL TO".to_string(), "NORTHBROOK".into()]
        );
        for width in [40.0, 60.0, 90.0] {
            for l in wrap_words(&font, line, width, 1) {
                assert!(font.width(&l) as f32 <= width, "{l} in {width}");
            }
        }
        let cut = wrap_words(&font, "WORKBENCHWORKBENCH", 40.0, 1);
        assert_eq!(cut.len(), 1);
        assert!(cut[0].ends_with("...") && font.width(&cut[0]) <= 40);
        // Twice the size wraps at half the letters.
        assert!(wrap_words(&font, line, full, 2).len() > 1);

        // Drawn: one row of glyphs a line.
        app.add_systems(Update, draw_kit_text);
        let text = app
            .world_mut()
            .spawn(KitText::new(Localized::verbatim(line), TEXT).wrap(full - 1.0))
            .id();
        app.update();
        let rows = app.world().get::<Children>(text).unwrap().len();
        assert_eq!(rows, 2, "two lines");
        assert_eq!(
            app.world().get::<Node>(text).unwrap().flex_direction,
            FlexDirection::Column
        );
    }

    /// The window height picks a whole number: 2 at 900 and 1080, 3 at
    /// 1440, 4 at 2160, never below 1 (design 6).
    #[test]
    fn the_ui_scale_is_a_whole_number_from_the_window_height() {
        for (h, s) in [
            (240, 1),
            (449, 1),
            (720, 1),
            (899, 1),
            (900, 2),
            (1080, 2),
            (1349, 2),
            (1350, 3),
            (1440, 3),
            (2160, 4),
        ] {
            assert_eq!(ui_scale_for(h), s, "{h} px");
        }
    }

    /// No two opposite margins in `slices.json` add up to more than the
    /// piece, and every piece the game draws is in it, at the size its render
    /// has (the art's own file, not a copy).
    #[test]
    fn slice_margins_never_exceed_a_piece() {
        let slices = slices();
        for (name, p) in &slices.pieces {
            if let Some([top, right, bottom, left]) = p.slice {
                assert!(left + right <= p.w, "{name}: {left}+{right} > {}", p.w);
                assert!(top + bottom <= p.h, "{name}: {top}+{bottom} > {}", p.h);
            }
        }
        let dir = assets_dir();
        for (set, names) in [(Set::Stone, &STONE[..]), (Set::Oak, &OAK[..])] {
            for name in names {
                let key = set.key(name);
                let p = slices.piece(&key);
                let file = match set {
                    Set::Stone => format!("ui/stone/{name}.png"),
                    Set::Oak => format!("ui/oak/{name}.png"),
                };
                let (w, h) = image::image_dimensions(dir.join(&file)).unwrap();
                assert_eq!(
                    (w, h),
                    (p.w * slices.render_px, p.h * slices.render_px),
                    "{file} is the 8x render of a {}x{} piece",
                    p.w,
                    p.h
                );
            }
        }
        for name in ROCKS {
            let (pw, ph) = slices.rock_panels[name];
            let (w, h) =
                image::image_dimensions(dir.join(format!("ui/rock/rock-{pw}x{ph}.png"))).unwrap();
            assert_eq!((w, h), (pw * slices.rock_px, ph * slices.rock_px), "{name}");
        }
    }

    /// The kit's textures are sampled linear (the owner's UI exception), and
    /// the pixel font nearest; baked for a scale they are exactly that many
    /// texels a native pixel, so a corner is its native size times the scale.
    #[test]
    fn the_kit_bakes_linear_and_the_font_nearest() {
        let slices = slices();
        let dir = assets_dir();
        let px = decode(&dir.join("ui/stone/button-idle.png"));
        for scale in [1, 2, 3, 4] {
            let image = bake(&px, slices.render_px, scale, None, true);
            assert_eq!(image.width(), 48 * scale);
            assert_eq!(image.height(), 22 * scale);
            assert_eq!(image.sampler, ImageSampler::linear(), "kit at {scale}");
            let NodeImageMode::Sliced(s) =
                NodeImageMode::Sliced(slicer_at(slices.piece("button-idle").slice.unwrap(), scale))
            else {
                unreachable!()
            };
            // A corner of 8 native px is 8 * scale texels, drawn at one over
            // the scale: 8 UI units, 8 * UiScale screen pixels.
            assert_eq!(s.border.min_inset.x * s.max_corner_scale, 8.0);
        }
        let font = font_image(decode(&dir.join("fonts/kit-font.png")));
        assert_eq!(font.sampler, ImageSampler::nearest(), "the pixel font");
    }

    /// A lying piece stood on end in an 8 x 270 groove is laid out 270 x 8
    /// about the groove's middle, so the quarter turn covers the groove.
    #[test]
    fn a_piece_on_end_covers_its_parent_after_the_turn() {
        let (left, top, w, h) = on_end_box(Vec2::new(8.0, 270.0));
        assert_eq!((w, h), (270.0, 8.0));
        assert_eq!(left + w / 2.0, 4.0, "centred across");
        assert_eq!(top + h / 2.0, 135.0, "centred down");
    }

    /// A window grown a step re-bakes the kit, and every 9-slice of it takes
    /// the new scale's margins: a panel spawned with `nine` alone (no
    /// `KitPiece`, as the pump house's frame was) as well as a marked one,
    /// so no corner is drawn off the old scale's texels.
    #[test]
    fn a_rescale_reslices_every_panel_marked_or_not() {
        let mut app = App::new();
        install_bare(&mut app);
        app.init_resource::<UiScale>()
            .add_systems(Update, follow_window);
        let (bare, marked) = {
            let kit = app.world().resource::<UiKit>();
            assert_eq!(kit.scale, 2);
            (
                kit.nine(Set::Stone, "frame"),
                (
                    kit.nine(Set::Stone, "button-idle"),
                    KitPiece(Set::Stone.key("button-idle")),
                ),
            )
        };
        let bare = app.world_mut().spawn(bare).id();
        let marked = app.world_mut().spawn(marked).id();
        let mut window = Window::default();
        window.resolution.set_physical_resolution(2560, 1440);
        app.world_mut().spawn((window, PrimaryWindow));
        app.update();
        assert_eq!(app.world().resource::<UiKit>().scale, 3);
        for (e, key) in [
            (bare, Set::Stone.key("frame")),
            (marked, Set::Stone.key("button-idle")),
        ] {
            let node = app.world().get::<ImageNode>(e).unwrap();
            let NodeImageMode::Sliced(s) = &node.image_mode else {
                panic!("{key} sliced");
            };
            let want = app
                .world()
                .resource::<UiKit>()
                .slices
                .piece(&key)
                .slice
                .unwrap();
            assert_eq!(s.border.min_inset.y, want[0] as f32 * 3.0, "{key}");
            assert_eq!(s.max_corner_scale, 1.0 / 3.0, "{key}");
        }
    }

    /// The map frame is drawn with no centre: the slicer always fills one,
    /// so the bake clears it.
    #[test]
    fn the_map_frame_is_hollow() {
        let slices = slices();
        let p = slices.piece("map-frame");
        let px = decode(&assets_dir().join("ui/stone/map-frame.png"));
        let image = bake(&px, slices.render_px, 2, p.slice, true);
        let at = |x: u32, y: u32| image.get_color_at(x, y).unwrap().alpha();
        assert_eq!(at(64, 64), 0.0, "the centre is cleared");
        assert!(at(64, 4) > 0.5, "the moulding stays");
    }

    /// The kit font covers every letter, digit and the punctuation the
    /// labels use, and C, G and S are the kit's open ones.
    #[test]
    fn the_kit_font_has_every_label_glyph() {
        let json = std::fs::read_to_string(assets_dir().join("fonts/kit-font.json")).unwrap();
        let (layout, order, [height, ..]) = font_layout(&json).unwrap();
        assert_eq!(height, 7);
        let have: std::collections::HashSet<char> = order.iter().map(|g| g.0).collect();
        for c in ('A'..='Z').chain('0'..='9') {
            assert!(have.contains(&c), "{c}");
        }
        // Every key cap the Input page can print, a rebind's and a fixed
        // one's, and its waiting cap.
        use crate::controls::{Key, key_label};
        let caps = crate::controls::ASSIGNABLE
            .iter()
            .copied()
            .chain([KeyCode::Escape])
            .map(key_label)
            .chain([
                Key::Mouse(MouseButton::Left).label(),
                Key::Mouse(MouseButton::Right).label(),
                Key::Wheel.label(),
                pbd_core::locale::tr("menu.input.press_a_key"),
            ])
            .chain(crate::controls::Tab::ALL.map(|t| t.label()));
        for label in caps {
            for c in label.chars().filter(|c| *c != ' ') {
                assert!(have.contains(&c), "{c} in {label}");
            }
        }
        assert_eq!(layout.len(), order.len());
    }

    /// The interface's colours come from this module: no UI file keeps its
    /// own `const` colour (spec, "One palette module for the interface").
    /// The map's own art (its sites, its ramps) is the map's, not the
    /// interface's, and is not scanned.
    #[test]
    fn no_ui_file_keeps_its_own_palette() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for file in [
            "loading.rs",
            "desktop/menu.rs",
            "desktop/pack.rs",
            "desktop/slots.rs",
            "desktop/equipment.rs",
            "desktop/guide.rs",
            "desktop/compass_bar.rs",
            "desktop/overlay_ui.rs",
            "desktop/time_ui.rs",
            "desktop/weather_ui.rs",
            "desktop/hud.rs",
        ] {
            let text = std::fs::read_to_string(src.join(file)).unwrap();
            for (n, line) in text.lines().enumerate() {
                let l = line.trim_start();
                let own = l.starts_with("const ")
                    || l.starts_with("pub const ")
                    || l.starts_with("pub(super) const ");
                assert!(
                    !(own && (l.contains(": Color = Color::") || l.contains(": (f32, f32, f32)"))),
                    "{file}:{}: a colour of its own: {l}",
                    n + 1
                );
            }
        }
    }

    /// Every text pair a player reads clears 4.5:1 (spec delta, "Text on the
    /// interface is legible"), measured on the tokens themselves.
    #[test]
    fn tokens_clear_four_and_a_half_to_one() {
        let pairs = [
            ("TEXT on FACE", TEXT, FACE),
            ("TEXT on WELL", TEXT, WELL),
            ("TEXT_DIM on FACE", TEXT_DIM, FACE),
            ("TITLE on FACE", TITLE, FACE),
            ("LABEL on idle stone", LABEL, hex(0x3e586e)),
            ("LABEL on hovered stone", LABEL, STONE_MID),
            ("LABEL on pressed stone", LABEL, FACE),
            ("LABEL_DIM on disabled stone", LABEL_DIM, WELL),
            ("TAB_DIM on a shut tab", TAB_DIM, FACE),
            ("CUT on the compass", CUT, hex(0x92a3b2)),
            ("NORTH on the compass", NORTH, hex(0x92a3b2)),
            ("OAK_LABEL on oak", OAK_LABEL, hex(0xab8465)),
            ("RUNE on WELL", RUNE, WELL),
        ];
        for (what, a, b) in pairs {
            let c = contrast(a, b);
            assert!(c >= 4.5, "{what}: {c:.2}:1");
        }
    }

    /// The tooltip stands above its slot, clear of the slot's and its
    /// neighbours' counts, below it only with no room above, and inside the
    /// window; it shows only over a node with words while a menu holds the
    /// pointer.
    #[test]
    fn a_tooltip_stands_over_its_slot_only_while_a_menu_holds_the_pointer() {
        let window = Vec2::new(720.0, 450.0);
        let tip = Vec2::new(60.0, 14.0);
        // Above a slot in the middle, centred on it.
        let slot = Rect::new(100.0, 200.0, 124.0, 224.0);
        assert_eq!(tooltip_at(slot, tip, window), Vec2::new(82.0, 183.0));
        // The hotbar at the bottom: above it still, never off the bottom.
        let hotbar = Rect::new(220.0, 416.0, 244.0, 440.0);
        assert_eq!(tooltip_at(hotbar, tip, window).y, 399.0);
        // At the left edge it is held inside the window; at the top, with no
        // room above, it goes below.
        let corner = Rect::new(0.0, 0.0, 24.0, 24.0);
        assert_eq!(tooltip_at(corner, tip, window), Vec2::new(3.0, 27.0));
        let right = Rect::new(700.0, 200.0, 720.0, 224.0);
        assert_eq!(tooltip_at(right, tip, window).x, 657.0);

        let mut app = App::new();
        install_bare(&mut app);
        app.insert_resource(crate::controls::MenuOpen(true))
            .insert_resource(UiScale(2.0))
            .add_systems(Startup, spawn_tooltip)
            .add_systems(Update, show_tooltip);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let slot = app
            .world_mut()
            .spawn((
                Node::default(),
                Interaction::Hovered,
                Tooltip(Localized::verbatim("12")),
                InheritedVisibility::VISIBLE,
                ComputedNode {
                    size: Vec2::splat(48.0),
                    inverse_scale_factor: 0.5,
                    ..default()
                },
                UiGlobalTransform::from_xy(224.0, 424.0),
            ))
            .id();
        app.update();
        let shown = |app: &mut App| {
            let world = app.world_mut();
            let node = world
                .query_filtered::<&Node, With<TooltipBox>>()
                .single(world)
                .unwrap()
                .clone();
            let words = world
                .query_filtered::<&Text, With<TooltipWords>>()
                .single(world)
                .unwrap()
                .0
                .clone();
            (node.display, node.left, words)
        };
        // Over the slot (native 100..124 across), centred: the box has no
        // size before its first layout.
        assert_eq!(
            shown(&mut app),
            (Display::Flex, px(112.0), "12".to_string())
        );
        app.world_mut()
            .resource_mut::<crate::controls::MenuOpen>()
            .0 = false;
        app.update();
        assert_eq!(shown(&mut app).0, Display::None, "no tooltip in play");
        app.world_mut()
            .resource_mut::<crate::controls::MenuOpen>()
            .0 = true;
        *app.world_mut().get_mut::<Interaction>(slot).unwrap() = Interaction::None;
        app.update();
        assert_eq!(shown(&mut app).0, Display::None, "nothing hovered");
    }

    /// An instrument for the "corners 28 px, pixel exact at scale 2"
    /// capture (`docs/screenshots/stone-and-wood-ui/README.md`): writes the
    /// oak and stone frames as the game bakes them at scale 2 to
    /// `target/kit-dump/`, for `tools/art/measure_corners.py` to find in a
    /// capture. Run with `--ignored`; it asserts nothing the other tests do
    /// not.
    #[test]
    #[ignore]
    fn dump_the_frames_baked_at_scale_two() {
        let slices = Slices::load();
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/kit-dump");
        std::fs::create_dir_all(&out).unwrap();
        for (name, path) in [
            ("oak-frame", "ui/oak/frame.png"),
            ("stone-frame", "ui/stone/frame.png"),
        ] {
            let pixels = decode(&assets_dir().join(path));
            let image = bake(&pixels, slices.render_px, 2, None, true);
            let size = image.size();
            let data = image.data.clone().expect("baked on the CPU");
            let png = RgbaImage::from_raw(size.x, size.y, data).expect("rgba8");
            png.save(out.join(format!("{name}@2.png"))).unwrap();
        }
    }
}

/// The UI's layers, lowest first (owner, 2026-12-04: "menu, map, pack,
/// goals/compass, then overlay"): a node's `GlobalZIndex` comes from its
/// layer, so a higher layer always draws over a lower one. Only the
/// hammer markers take theirs from here so far; the screens that still set
/// their own number are listed in `building-planner` design, "Hammer
/// markers: where to finish".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UiLayer {
    /// Markers over the world: under every panel.
    Overlay,
    /// The HUD: missions, the compass, the site panel, the hotbar.
    Hud,
    /// The pack.
    Pack,
    /// The map.
    Map,
    /// The menus: pause, settings, the stations' screens.
    Menu,
}

impl UiLayer {
    /// The layer's `GlobalZIndex`.
    pub const fn z(self) -> GlobalZIndex {
        GlobalZIndex(match self {
            UiLayer::Overlay => -1,
            UiLayer::Hud => 0,
            UiLayer::Pack => 20,
            UiLayer::Map => 30,
            UiLayer::Menu => 40,
        })
    }
}
