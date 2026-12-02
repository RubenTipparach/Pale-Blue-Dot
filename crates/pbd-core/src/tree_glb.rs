//! The baked trees (`intro-cutscene` design 23y): Sequoia's and Solaria's
//! species are glTF files written by `tools/art/flora_kits.py`, read here
//! into the same [`TreeModel`] the kit's builders make, so the impostor
//! bake, the near draw, the shadows and the fruit take them unchanged.
//!
//! A file holds one mesh per variant (`v0`..), each a bark primitive and a
//! crown primitive, non-indexed float attributes: `POSITION`, `NORMAL`,
//! `TEXCOORD_0`, and the kit's own `_CARD`, `_AO` and `_CARDUP`. The mesh's
//! extras carry the fruit anchors. Embedded in the build, so the kit is the
//! same on every machine and in every test.

use crate::tree_kit::{BAKE_TILT, Species, TreeModel, TreeVertex};

/// A species' baked file, if it is one of the baked species.
pub fn file_of(species: Species) -> Option<&'static [u8]> {
    Some(match species {
        Species::Redwood => include_bytes!("../../../assets/models/flora/redwood.glb"),
        Species::Spire => include_bytes!("../../../assets/models/flora/spire.glb"),
        Species::Glowcap => include_bytes!("../../../assets/models/flora/glowcap.glb"),
        Species::Orchard => include_bytes!("../../../assets/models/flora/orchard.glb"),
        Species::Blossom => include_bytes!("../../../assets/models/flora/blossom.glb"),
        Species::Parasol => include_bytes!("../../../assets/models/flora/parasol.glb"),
        _ => return None,
    })
}

/// A GLB's JSON and binary chunks.
fn chunks(glb: &[u8]) -> Result<(serde_json::Value, &[u8]), String> {
    let word = |at: usize| -> Result<u32, String> {
        glb.get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or_else(|| "a short GLB".to_string())
    };
    if word(0)? != 0x4654_6C67 || word(4)? != 2 {
        return Err("not a glTF 2 binary".into());
    }
    let json_len = word(12)? as usize;
    if word(16)? != 0x4E4F_534A {
        return Err("the first chunk is not JSON".into());
    }
    let json = &glb[20..20 + json_len];
    let at = 20 + json_len;
    let bin_len = word(at)? as usize;
    if word(at + 4)? != 0x004E_4942 {
        return Err("the second chunk is not BIN".into());
    }
    let bin = glb
        .get(at + 8..at + 8 + bin_len)
        .ok_or_else(|| "a short BIN chunk".to_string())?;
    let doc = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    Ok((doc, bin))
}

/// An accessor's floats, `width` to an element.
fn floats(
    doc: &serde_json::Value,
    bin: &[u8],
    accessor: u64,
    width: usize,
) -> Result<Vec<f32>, String> {
    let acc = &doc["accessors"][accessor as usize];
    if acc["componentType"].as_u64() != Some(5126) {
        return Err("an accessor not of floats".into());
    }
    let count = acc["count"].as_u64().ok_or("an accessor with no count")? as usize;
    let view = &doc["bufferViews"][acc["bufferView"].as_u64().ok_or("no view")? as usize];
    let offset = view["byteOffset"].as_u64().unwrap_or(0) as usize
        + acc["byteOffset"].as_u64().unwrap_or(0) as usize;
    let bytes = bin
        .get(offset..offset + count * width * 4)
        .ok_or("an accessor past its buffer")?;
    Ok(bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect())
}

/// Variant `v` of a baked species, as the kit's builders make one.
pub fn model(species: Species, v: u32) -> Result<TreeModel, String> {
    let glb = file_of(species).ok_or("not a baked species")?;
    let (doc, bin) = chunks(glb)?;
    let mesh = doc["meshes"]
        .as_array()
        .and_then(|m| m.iter().find(|m| m["name"] == format!("v{v}")))
        .ok_or_else(|| format!("{}: no variant {v}", species.name()))?;
    let mut bark = Vec::new();
    let mut leaves = Vec::new();
    for prim in mesh["primitives"].as_array().ok_or("no primitives")? {
        let a = &prim["attributes"];
        let get = |name: &str, width: usize| -> Result<Vec<f32>, String> {
            floats(
                &doc,
                bin,
                a[name].as_u64().ok_or_else(|| format!("no {name}"))?,
                width,
            )
        };
        let (p, n, uv) = (
            get("POSITION", 3)?,
            get("NORMAL", 3)?,
            get("TEXCOORD_0", 2)?,
        );
        let (card, ao, up) = (get("_CARD", 1)?, get("_AO", 1)?, get("_CARDUP", 1)?);
        let leaf = prim["material"].as_u64() == Some(1);
        let out = if leaf { &mut leaves } else { &mut bark };
        for i in 0..card.len() {
            out.push(TreeVertex {
                position: [p[3 * i], p[3 * i + 1], p[3 * i + 2]],
                normal: [n[3 * i], n[3 * i + 1], n[3 * i + 2]],
                uv: [uv[2 * i], uv[2 * i + 1]],
                card: card[i],
                ao: ao[i],
                card_up: up[i],
                leaf,
                vine: false,
            });
        }
    }
    let anchors = mesh["extras"]["anchors"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    let a = a.as_array()?;
                    Some([
                        a.first()?.as_f64()? as f32,
                        a.get(1)?.as_f64()? as f32,
                        a.get(2)?.as_f64()? as f32,
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    let n_bark = bark.len();
    let mut vertices = bark;
    vertices.extend(leaves);
    // The kit's box, as `tree_kit::build` frames a built tree.
    let (mut top, mut reach) = (0.0f32, 0.0f32);
    for v in &vertices {
        top = top.max(v.position[1]);
        reach = reach.max(v.position[0].abs()).max(v.position[2].abs());
    }
    let height = top * 1.02;
    let width = 2.0 * reach * 1.04;
    let tilt = BAKE_TILT as f32;
    Ok(TreeModel {
        species,
        variant: v,
        vertices,
        bark: n_bark,
        vines: 0,
        anchors,
        height,
        width,
        lo: -width / 2.0 * tilt.sin(),
        hi: height * tilt.cos() + width / 2.0 * tilt.sin(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree_kit::{BAKED_SPECIES, VARIANTS};

    #[test]
    fn every_baked_species_reads_back_whole() {
        for s in BAKED_SPECIES {
            for v in 0..VARIANTS {
                let m = model(s, v).unwrap_or_else(|e| panic!("{}: {e}", s.name()));
                assert!(m.bark > 0 && m.vertices.len() > m.bark, "{} v{v}", s.name());
                assert_eq!(m.vertices.len() % 3, 0, "whole triangles");
                assert!(
                    m.vertices.iter().all(|t| t
                        .position
                        .iter()
                        .chain(&t.normal)
                        .all(|x| x.is_finite())),
                    "{} v{v}: finite",
                    s.name()
                );
                // Smooth, unit normals (CLAUDE.md: no flat shading).
                for t in &m.vertices {
                    let l = t.normal.iter().map(|x| x * x).sum::<f32>().sqrt();
                    assert!((l - 1.0).abs() < 1e-3, "{} v{v}: a unit normal", s.name());
                }
                assert!(m.height > 1.0, "{} v{v} stands up", s.name());
                // Inside its world's cull bound at the largest size roll.
                let bound = if matches!(s, Species::Redwood | Species::Spire | Species::Glowcap) {
                    crate::flora_kit::Roster::SEQUOIA.reach_m
                } else {
                    crate::flora_kit::Roster::SOLARIA.reach_m
                };
                let reach = m
                    .vertices
                    .iter()
                    .map(|t| t.position.iter().map(|x| x * x).sum::<f32>().sqrt())
                    .fold(0.0, f32::max);
                assert!(reach * 1.2 < bound, "{} v{v} reaches {reach}", s.name());
                assert!(m.vertices.len() < 1 << 16, "the near draw's vertex range");
            }
        }
    }

    #[test]
    fn the_giant_redwood_is_a_giant_and_the_glowcap_a_mushroom() {
        for v in 0..VARIANTS {
            let r = model(Species::Redwood, v).unwrap();
            assert!((20.0..32.0).contains(&r.height), "redwood {}", r.height);
            // A bole about two of Sequoia's 2.12 m cells across at its foot.
            let foot = r.vertices[..r.bark]
                .iter()
                .filter(|t| t.position[1] < 0.05)
                .map(|t| t.position[0].hypot(t.position[2]))
                .fold(0.0f32, f32::max);
            assert!((1.8..2.6).contains(&foot), "redwood foot radius {foot}");
            // Bare for most of its height: no crown below 12 m.
            let lowest = r.vertices[r.bark..]
                .iter()
                .map(|t| t.position[1])
                .fold(f32::MAX, f32::min);
            assert!(lowest > 10.0, "the crown starts at {lowest} m");
            let g = model(Species::Glowcap, v).unwrap();
            assert!((2.5..5.5).contains(&g.height), "glowcap {}", g.height);
        }
    }
}
