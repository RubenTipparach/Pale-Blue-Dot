//! Wells (`building-planner` design 18): a building planner preset of one
//! cell, set out and built piece by piece like any blueprint. Its shaft goes
//! [`WallTunables::well_depth`] layers below its ground, one dug layer a
//! piece, then the lining at its foot, the parapet, the windlass and, for a
//! well house, its roof on posts.
//!
//! The water is a look and a source of buckets, never a cell of the water
//! rule: it does not flow and never floods the shaft. A finished well fills
//! an empty bucket with fresh water without being used up, and serves
//! [`WallTunables::well_serves`] residents of the town it stands in
//! (`town-growth` design 6, built later: [`served`]).
//!
//! One rule for single player and the server: [`water_here`] and [`draw`].

use super::planner::WallTunables;
use super::{Piece, Shape};
#[cfg(test)]
use crate::goods::Good;
use crate::inventory::{Item, Slots, Stack};
use crate::terrain::Material;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The kit a well's pieces are made of: the fieldstone of its lining and
/// parapet, and the costs' row (`building_costs.ron`, `wells`).
pub const WELL_KIT: &str = "well";
/// The kit a well house's posts and shingle roof are cut in.
pub const ROOF_KIT: &str = "timber";

/// A part of a well. Ids never renamed once shipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum Part {
    /// One dug layer of the shaft.
    Shaft,
    /// The fieldstone lining, at the shaft's foot.
    Lining,
    /// The fieldstone ring round the top, its coping rounded.
    Parapet,
    /// The posts and windlass, with its bucket (a baked model).
    Windlass,
    /// A well house's shingle roof on four posts.
    Roof,
}

impl Part {
    /// Its id in slots and in the locale file's `build.well.*`.
    pub fn id(self) -> &'static str {
        match self {
            Part::Shaft => "shaft",
            Part::Lining => "lining",
            Part::Parapet => "parapet",
            Part::Windlass => "windlass",
            Part::Roof => "roof",
        }
    }
}

/// A well preset (`blueprints.ron`, `wells`): its id is saved in a site's
/// record and never renamed; its name is `blueprint.preset.<id>`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WellPreset {
    pub id: String,
    /// A well house: a roof on posts over the windlass.
    pub roofed: bool,
}

/// A well set out on a site (the `building-site` record's `well`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct WellPlan {
    /// The preset, `well` or `well-house`.
    pub preset: String,
    pub cell: u32,
    /// The ground's first air layer in the cell when it was set out.
    pub ground: u16,
}

/// The pieces of a well, in the order they are built: the shaft from the
/// top down, the lining at its foot, the parapet, the windlass, and a well
/// house's roof.
pub fn pieces(plan: &WellPlan, roofed: bool, tun: &WallTunables) -> Vec<Piece> {
    let (cell, g) = (plan.cell, plan.ground);
    let depth = tun.well_depth.min(g);
    let mut out: Vec<Piece> = (1..=depth)
        .map(|d| {
            Piece::new(
                WELL_KIT,
                Shape::Well {
                    cell,
                    layer: g - d,
                    part: Part::Shaft,
                },
            )
        })
        .collect();
    let foot = g - depth;
    for (layer, part) in [
        (foot, Part::Lining),
        (g, Part::Parapet),
        (g, Part::Windlass),
    ] {
        out.push(Piece::new(WELL_KIT, Shape::Well { cell, layer, part }));
    }
    if roofed {
        out.push(Piece::new(
            WELL_KIT,
            Shape::Well {
                cell,
                layer: g,
                part: Part::Roof,
            },
        ));
    }
    out
}

/// The ground a well is asked about: the top block under its cell, its
/// biome, and whether the body has water at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WellGround {
    /// The block the ground's first air layer stands on.
    pub top: Material,
    pub desert: bool,
    /// An airless or dry body: no water under any ground.
    pub dry_body: bool,
}

/// Why a well is refused: "No water here", the locale's `well.no_water`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoWater;

impl NoWater {
    pub fn key(self) -> &'static str {
        "well.no_water"
    }
}

/// Whether a well can be dug on `ground` (design 18): any ground with soil
/// under it on a body with water; never in a desert, on bare rock or on an
/// airless body.
pub fn water_here(ground: WellGround) -> Result<(), NoWater> {
    let soil = matches!(
        ground.top,
        Material::Soil
            | Material::Grass
            | Material::DryGrass
            | Material::JungleGrass
            | Material::Dirt
            | Material::Snow
    );
    if ground.dry_body || ground.desert || !soil {
        return Err(NoWater);
    }
    Ok(())
}

/// Why a bucket is not filled at a well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// No finished well there.
    NoWell,
    /// The hand does not hold an empty bucket.
    NoBucket,
}

/// The piece whose standing finishes a well, by which it is drawn from: its
/// windlass, which stands only on its parapet over its lining.
pub fn windlass(cell: u32, ground: u16) -> Piece {
    Piece::new(
        WELL_KIT,
        Shape::Well {
            cell,
            layer: ground,
            part: Part::Windlass,
        },
    )
}

/// Whether a finished well stands in `cell` on `ground` among `pieces`.
pub fn finished(pieces: &BTreeMap<u64, Piece>, cell: u32, ground: u16) -> bool {
    let w = windlass(cell, ground);
    pieces.get(&w.id()) == Some(&w)
}

/// F at a finished well with an empty bucket or watering can in hand
/// (design 18; `crop-water` design 12): it is full of fresh water, and the
/// well is not used up. `well` is whether a finished well is there
/// ([`finished`]).
pub fn draw(well: bool, carried: &Slots) -> Result<Slots, Refused> {
    use crate::farming::water::{Fill, Vessel};
    if !well {
        return Err(Refused::NoWell);
    }
    let Some((vessel, Fill::Empty)) = Vessel::in_item(carried.held().map(|s| s.item)) else {
        return Err(Refused::NoBucket);
    };
    let full = vessel.filled(false).ok_or(Refused::NoBucket)?;
    let mut after = carried.clone();
    let at = after.selected();
    after.set(at, Some(Stack::new(Item::Good(full), 1)));
    Ok(after)
}

/// How many residents `wells` finished wells serve (`town-growth` design
/// 6's water need, built later): `well_serves` each.
pub fn served(wells: usize, tun: &WallTunables) -> u32 {
    tun.well_serves.saturating_mul(wells as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tun() -> WallTunables {
        super::super::planner::Tunables::shipped().walls
    }

    fn plan() -> WellPlan {
        WellPlan {
            preset: "well".into(),
            cell: 7,
            ground: 150,
        }
    }

    /// `player/building-planner`, wells: the shaft goes `well_depth` layers
    /// below the ground, a piece a layer, then the lining, parapet and
    /// windlass; a well house adds its roof.
    #[test]
    fn a_wells_shaft_goes_well_depth_layers_down() {
        let t = tun();
        assert_eq!(t.well_depth, 4);
        let ps = pieces(&plan(), false, &t);
        let shaft: Vec<u16> = ps
            .iter()
            .filter_map(|p| match p.shape {
                Shape::Well {
                    layer,
                    part: Part::Shaft,
                    ..
                } => Some(layer),
                _ => None,
            })
            .collect();
        assert_eq!(shaft, vec![149, 148, 147, 146]);
        assert!(ps.iter().any(|p| matches!(
            p.shape,
            Shape::Well {
                layer: 146,
                part: Part::Lining,
                ..
            }
        )));
        assert_eq!(ps.len(), 7);
        assert_eq!(pieces(&plan(), true, &t).len(), 8, "a well house's roof");
        let slots: std::collections::BTreeSet<String> = ps.iter().map(|p| p.shape.slot()).collect();
        assert_eq!(slots.len(), ps.len(), "every part its own slot");
    }

    /// `player/building-planner`, "A well in the desert": refused with "No
    /// water here", as on bare rock and an airless body.
    #[test]
    fn a_well_is_refused_where_there_is_no_water() {
        let ok = WellGround {
            top: Material::Grass,
            desert: false,
            dry_body: false,
        };
        assert_eq!(water_here(ok), Ok(()));
        assert_eq!(
            water_here(WellGround {
                top: Material::Sand,
                desert: true,
                ..ok
            }),
            Err(NoWater)
        );
        assert_eq!(
            water_here(WellGround {
                top: Material::Rock,
                ..ok
            }),
            Err(NoWater)
        );
        assert_eq!(
            water_here(WellGround {
                dry_body: true,
                ..ok
            }),
            Err(NoWater)
        );
        assert_eq!(NoWater.key(), "well.no_water");
    }

    /// `player/building-planner`, "Drawing water": an empty bucket comes
    /// out full of fresh water, and the well can be drawn from again at
    /// once; no well, or no empty bucket, is refused.
    #[test]
    fn a_finished_well_fills_an_empty_bucket_again_and_again() {
        let mut pieces = BTreeMap::new();
        assert!(!finished(&pieces, 7, 150));
        let w = windlass(7, 150);
        pieces.insert(w.id(), w);
        assert!(finished(&pieces, 7, 150));
        let mut hands = Slots::default();
        hands.set(
            hands.selected(),
            Some(Stack::new(Item::Good(Good::BUCKET), 1)),
        );
        let full = draw(finished(&pieces, 7, 150), &hands).unwrap();
        assert_eq!(
            full.held().map(|s| s.item),
            Some(Item::Good(Good::WATER_BUCKET))
        );
        assert_eq!(draw(true, &full).err(), Some(Refused::NoBucket));
        let again = draw(true, &hands).unwrap();
        assert_eq!(again, full, "the well is not used up");
        assert_eq!(draw(false, &hands).err(), Some(Refused::NoWell));
        // `crop-water` design 12: an empty watering can is filled too.
        hands.set(
            hands.selected(),
            Some(Stack::new(Item::Good(Good::WATERING_CAN), 1)),
        );
        assert_eq!(
            draw(true, &hands).unwrap().held().map(|s| s.item),
            Some(Item::Good(Good::FULL_WATERING_CAN))
        );
    }

    /// `town-growth`'s hook: a well serves `well_serves` (16) residents.
    #[test]
    fn a_well_serves_sixteen() {
        let t = tun();
        assert_eq!(t.well_serves, 16);
        assert_eq!(served(0, &t), 0);
        assert_eq!(served(3, &t), 48);
    }
}
