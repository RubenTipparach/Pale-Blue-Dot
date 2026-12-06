//! The shipped shaders parse and validate on the CPU, with naga, exactly as
//! the pipeline cache will have to compile them. Bevy reports a shader that
//! fails there as an error in the log while the app keeps running, drawing
//! nothing from that pipeline: a capture harness gets a picture with the planet
//! missing and no failing check anywhere. This is that check. Only the shaders
//! with no `#ifdef` can be validated here; the terrain's one `#import` (the
//! cloud module's weather-map read) is spliced in by `planet_surface_source`,
//! and the sky and water passes go through Bevy's preprocessor and are not.

use naga::valid::{Capabilities, ValidationFlags, Validator};

/// Parses and validates one shipped WGSL source and returns the entry points it
/// declares, so a pipeline's entry name is held against the file it names.
fn validated_entry_points(label: &str, source: &str) -> Vec<String> {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{label} must parse:\n{}", error.emit_to_string(source)));
    Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .unwrap_or_else(|error| {
            panic!(
                "{label} must validate:\n{}",
                error.emit_to_string_with_path(source, label)
            )
        });
    module
        .entry_points
        .iter()
        .map(|entry| entry.name.clone())
        .collect()
}

/// `planet_surface.wgsl` as Bevy's composer hands it to naga for the draw
/// pipeline: its import of the cloud module replaced by that module's own
/// items, and no shader defs set. The terrain imports only functions and
/// names nothing it does not also define, so splicing the module whole is the
/// composition.
pub(crate) fn planet_surface_source() -> String {
    planet_surface_with(&[])
}

/// The terrain shader with the shader defs `defs` set, as a variant's
/// pipeline compiles it.
fn planet_surface_with(defs: &[&str]) -> String {
    let surface = include_str!("../../../assets/shaders/planet_surface.wgsl");
    let clouds: String = include_str!("../../../assets/shaders/clouds.wgsl")
        .lines()
        .filter(|line| !line.starts_with("#define_import_path"))
        .collect::<Vec<_>>()
        .join("\n");
    let import = "#import pbd::clouds::cloud_map_smooth";
    assert!(
        surface.contains(import),
        "planet_surface.wgsl's cloud import moved; update the splice"
    );
    let shadow = "#import pbd::sun_shadow::{SunCascades, sun_shadow_soft}";
    assert!(
        surface.contains(shadow),
        "planet_surface.wgsl's shadow import moved; update the splice"
    );
    let spliced = surface
        .replacen(import, &clouds, 1)
        .replacen(shadow, &sun_shadow_source(), 1);
    resolve_defs(&spliced, defs)
}

/// `sun_shadow.wgsl` as naga reads it: the module's items, without the
/// composer's import path.
pub(crate) fn sun_shadow_source() -> String {
    include_str!("../../../assets/shaders/sun_shadow.wgsl")
        .lines()
        .filter(|line| !line.starts_with("#define_import_path"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `sea.wgsl` as naga reads it: its import path is Bevy's composer's, not
/// WGSL.
pub(crate) fn sea_source() -> String {
    include_str!("../../../assets/shaders/sea.wgsl")
        .lines()
        .filter(|line| !line.starts_with("#define_import_path"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `beam_light.wgsl` (`pbd::beam`, `intro-cutscene` design 48) without its
/// import path line, as an importer sees its items.
pub(crate) fn beam_light_source() -> String {
    include_str!("../../../assets/shaders/beam_light.wgsl")
        .lines()
        .filter(|line| !line.starts_with("#define_import_path"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_beam_light_module_compiles() {
    validated_entry_points("beam_light.wgsl", &beam_light_source());
}

#[test]
fn the_sea_module_compiles() {
    validated_entry_points("sea.wgsl", &sea_source());
}

/// A shader's `#ifdef`/`#ifndef`/`#else`/`#endif` resolved as Bevy's
/// preprocessor resolves them for the shader defs `defs`: the branches not
/// taken dropped and the directive lines blanked, so line numbers keep. The
/// terrain's shadow caster and its `TERRAIN_OFF_*` instruments carry these,
/// and naga reads none of them: without this every check that parsed the
/// terrain stopped at the first `#ifdef SHADOW_CASTER`.
pub(crate) fn resolve_defs(source: &str, defs: &[&str]) -> String {
    let mut taking: Vec<bool> = Vec::new();
    let mut out = Vec::new();
    for line in source.lines() {
        let directive = line.trim_start();
        let name = |prefix: &str| directive.strip_prefix(prefix).map(str::trim);
        if let Some(def) = name("#ifdef ") {
            taking.push(defs.contains(&def));
        } else if let Some(def) = name("#ifndef ") {
            taking.push(!defs.contains(&def));
        } else if directive.starts_with("#else") {
            let last = taking.last_mut().expect("an #else outside any #ifdef");
            *last = !*last;
        } else if directive.starts_with("#endif") {
            taking.pop().expect("an #endif outside any #ifdef");
        } else {
            out.push(if taking.iter().all(|&t| t) { line } else { "" });
            continue;
        }
        out.push("");
    }
    assert!(taking.is_empty(), "an #ifdef with no #endif");
    out.join("\n")
}

#[test]
fn the_planet_surface_shader_compiles_with_the_entry_points_its_pipeline_names() {
    // The shadow caster's variant compiles too.
    validated_entry_points(
        "planet_surface.wgsl (SHADOW_CASTER)",
        &planet_surface_with(&["SHADOW_CASTER"]),
    );
    let entries = validated_entry_points("planet_surface.wgsl", &planet_surface_source());
    for entry in [
        "vertex",
        "fragment",
        "shadow_fragment",
        // `lighting-perf` 2.8: the terrain that leaves its traces, and the
        // half-size pass that runs them (`planet_reflect.rs`).
        "fragment_split",
        "reflect_gather",
    ] {
        assert!(
            entries.iter().any(|name| name == entry),
            "planet_surface.wgsl declares {entries:?}, and the draw pipeline asks for `{entry}`"
        );
    }
}

/// `reflect_compose.wgsl` as Bevy's composer hands it to naga: its import of
/// the full-screen vertex's output replaced by that struct.
pub(crate) fn reflect_compose_source() -> String {
    let source = include_str!("../../../assets/shaders/reflect_compose.wgsl");
    let import = "#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput";
    assert!(
        source.contains(import),
        "reflect_compose.wgsl's import moved; update the splice"
    );
    source.replacen(
        import,
        "struct FullscreenVertexOutput { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> }",
        1,
    )
}

#[test]
fn the_reflection_compose_compiles_with_the_entry_point_its_pipeline_names() {
    let entries = validated_entry_points("reflect_compose.wgsl", &reflect_compose_source());
    assert!(entries.iter().any(|name| name == "fragment"), "{entries:?}");
}

#[test]
fn the_visibility_shader_compiles_with_the_entry_points_its_pipelines_name() {
    let entries = validated_entry_points(
        "planet_visibility.wgsl",
        include_str!("../../../assets/shaders/planet_visibility.wgsl"),
    );
    for entry in ["clear_indirect", "compact_visible"] {
        assert!(
            entries.iter().any(|name| name == entry),
            "planet_visibility.wgsl declares {entries:?}, and a compute pipeline asks for `{entry}`"
        );
    }
}

/// The byte size naga lays a named struct out at in a shipped WGSL source, so
/// a Rust uniform can be held against the struct the shader actually declares
/// rather than against a number somebody typed after counting vec4s by hand.
pub(crate) fn wgsl_struct_size(label: &str, source: &str, name: &str) -> u32 {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{label} must parse:\n{}", error.emit_to_string(source)));
    let mut layouter = naga::proc::Layouter::default();
    layouter
        .update(module.to_ctx())
        .unwrap_or_else(|error| panic!("{label} must lay out: {error}"));
    let (handle, _) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("{label} declares no struct `{name}`"));
    layouter[handle].size
}

/// The lens drops' section of `water.wgsl` (`lens-drop-refraction`): the drop
/// field, its mapping from the lens's uv and where a pixel looks through it,
/// from the "Rain on glass" banner to the refraction that samples the scene.
/// It reads only the view's `lens`, `screen` and `mist_look` lanes, so with a
/// stand-in uniform for those it is WGSL that naga reads on its own and a GPU
/// test runs (`lens_gpu_tests`). The stand-in's `probe` lane is the test's.
pub(crate) fn lens_drops_source() -> String {
    let water = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let start = water
        .find("// ---- Rain on glass")
        .expect("water.wgsl's lens drops section moved; update the slice");
    let end = start
        + water[start..]
            .find("// `wipe` receives")
            .expect("water.wgsl's refraction through the drops moved; update the slice");
    format!(
        "struct LensView {{ lens: vec4<f32>, screen: vec4<f32>, mist_look: vec4<f32>, probe: vec4<f32> }}\n\
         @group(0) @binding(0) var<uniform> view: LensView;\n{}",
        &water[start..end]
    )
}

/// The lens drops read no lane of the view but the three the stand-in has,
/// and the shipped lens samples the scene where `rd_lens` says, toward the
/// drop's centre: `uv + offset`, never Tenebris's `uv - n`.
#[test]
fn the_lens_drops_compile_on_their_own_and_the_lens_looks_where_they_say() {
    validated_entry_points("water.wgsl's lens drops", &lens_drops_source());
    let water = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let start = water
        .find("fn refract_through_drops(")
        .expect("the refraction is gone");
    let body = &water[start..start + water[start..].find("\n}\n").unwrap()];
    assert!(body.contains("let lens = rd_lens(drop_uv,t,l0,l1,l2);"));
    assert!(body.contains("clamp(uv+lens.offset,vec2(0.),vec2(1.))"));
    assert!(!body.contains("uv-n"), "Tenebris's outward sample is back");
}

/// The drawn sea is the table the hulls float on, read from the uniform: the
/// water pass's vertex stage displaces by `sea_surface(view.sea, ...)` and
/// writes no wave of its own. A literal sine left in it would be a second sea
/// the physics knows nothing about.
#[test]
fn the_water_vertex_draws_the_sea_table_and_no_literal_waves() {
    // Line endings as committed, whatever the checkout made of them.
    let source = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let start = source
        .find("@vertex")
        .expect("water.wgsl has a vertex stage");
    let body = &source[start..];
    let end = body.find("\n}\n").expect("the vertex stage ends");
    let body = &body[..end];
    assert!(
        body.contains("sea_surface(view.sea,"),
        "the displacement reads the table from the view uniform"
    );
    for literal in ["sin(", "cos("] {
        assert!(
            !body.contains(literal),
            "the vertex stage computes a wave of its own: {literal}"
        );
    }
}

/// The partition rule (`detail-fade`, `distance-lod-fade`): the visibility
/// pass lists a cell for a partition by it and the surface pass builds and
/// keeps the cell's pixels by it, so the two copies are one rule only while
/// they are the same text. A landing's dissolve draws each partition from its
/// own set's records on that agreement (`two-set-dissolve`).
#[test]
fn the_partition_rule_is_the_same_in_both_passes() {
    let visibility =
        include_str!("../../../assets/shaders/planet_visibility.wgsl").replace("\r\n", "\n");
    let surface = include_str!("../../../assets/shaders/planet_surface.wgsl").replace("\r\n", "\n");
    for name in [
        "fn partition_of(",
        "fn band_t(",
        "fn band_cos_in(",
        "fn owner_fine_in(",
        "fn covered_by_finer_in(",
    ] {
        let body = |source: &str| {
            let start = source.find(name).expect("the function is defined");
            let end = source[start..].find("\n}\n").expect("the function ends");
            source[start..start + end].to_string()
        };
        assert_eq!(body(&visibility), body(&surface), "{name} differs");
    }
}

/// `lighting-model` L1: the terrain's sun constants are the core's, so the
/// sun the CPU computes (for the sky's light) and the one each fragment does
/// are one sun.
#[test]
fn the_terrains_sun_after_the_air_is_the_cores() {
    for src in [
        include_str!("../../../assets/shaders/planet_surface.wgsl"),
        include_str!("../../../assets/shaders/field_lit.wgsl"),
    ] {
        sun_constants_match(src);
    }
}

fn sun_constants_match(src: &str) {
    let vec_of = |name: &str| -> [f32; 3] {
        let at = src
            .find(&format!("const {name} = vec3<f32>("))
            .unwrap_or_else(|| panic!("{name} is gone from planet_surface.wgsl"));
        let rest = &src[at..];
        let open = rest.find('(').unwrap() + 1;
        let close = rest.find(')').unwrap();
        let v: Vec<f32> = rest[open..close]
            .split(',')
            .map(|x| x.trim().parse().unwrap())
            .collect();
        [v[0], v[1], v[2]]
    };
    use pbd_core::sky_light::{SUN_NOW, TAU, sun_norm};
    let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
    assert!(close(vec_of("SKY_TAU"), TAU));
    assert!(close(vec_of("SUN_NOW"), SUN_NOW));
    assert!(close(vec_of("SUN_NORM"), sun_norm()), "{:?}", sun_norm());
    assert!(src.contains(&format!(
        "const SKY_TAU_M = {};",
        pbd_core::sky_light::TAU_M
    )));
}

/// `wet-near-detail`: the new model's wet film draws the rain's fine detail
/// only within the reach, and skips it past there; today's model is not
/// gated.
#[test]
fn rain_detail_is_gated_near_the_eye_in_the_new_model_only() {
    let src = include_str!("../../../assets/shaders/planet_surface.wgsl");
    let gate = src
        .find("var near_detail = 1.;")
        .expect("the near-detail gate is gone from the wet branch");
    let after = &src[gate..];
    let new_only = after.find("if params.light.x > 0.5 {").unwrap();
    let fade = after
        .find("smoothstep(reach-max(params.rain_near.y,0.),reach,distance_to_camera)")
        .unwrap();
    assert!(
        new_only < fade,
        "the fade must sit inside the new model's branch"
    );
    for skipped in [
        "if rings > 0.001 && near_detail > 0.001 {",
        "pg *= near_detail;",
        "if side_w > 0.001 && near_detail > 0.001 {",
        "side_w*near_detail",
    ] {
        assert!(after.contains(skipped), "missing `{skipped}`");
    }
}

/// `sun-in-space`: the sun is one function, `sun_disc_light`, which the dome
/// adds only from inside the shell (from outside it has fragments only where
/// its shell is, and the sun above the rim had none) and the `SUN_DISC` quad
/// adds from outside, through the air's extinction faded in over the
/// `high-haze` hand-over. Its quad reaches past where the glow is visible.
#[test]
fn the_sun_is_drawn_from_outside_the_shell_by_its_own_quad() {
    let src = include_str!("../../../assets/shaders/sky_atmosphere.wgsl").replace("\r\n", "\n");
    let light = wgsl_fn_body(&src, "sun_disc_light");
    assert!(light.contains("let glow = pow(max(cosine,0.0),1800.0)*0.55;"));
    let quad = src.find("#ifdef SUN_DISC").expect("the SUN_DISC variant");
    let dome = src.find("#else\n@fragment").expect("the dome's variant");
    assert!(quad < dome && src.trim_end().ends_with("#endif"));
    let (quad_src, dome_src) = (&src[quad..dome], &src[dome..]);
    assert!(quad_src.contains("fn vertex(") && quad_src.contains("fn fragment("));
    assert!(
        dome_src.contains(
            "    if (inside) {\n        let sun_light = sun_disc_light(cosine,camera,sun);"
        ),
        "the dome draws the sun from inside the shell only"
    );
    assert_eq!(dome_src.matches("sun_disc_light(").count(), 1);
    for line in [
        "if (length(camera) < sky.atmosphere.x) {",
        "let light = sun_disc_light(clamp(dot(direction,sun),-1.0,1.0),camera,sun);",
        "let handover = smoothstep(0.0,handover_m(),max(altitude-shell,0.0));",
        "let through = mix(vec3<f32>(1.0),exp(-beta*depth),handover);",
        "return vec4<f32>(light.rgb*through,0.0);",
    ] {
        assert!(quad_src.contains(line), "missing `{line}`");
    }
    // The quad's edge is where the glow has faded to nothing.
    let reach: f32 = src
        .split("const SUN_REACH_TAN: f32 = ")
        .nth(1)
        .and_then(|rest| rest.split(';').next())
        .and_then(|v| v.parse().ok())
        .expect("SUN_REACH_TAN");
    let edge = 0.55 * (1.0 / (1.0 + reach * reach).sqrt()).powf(1800.0);
    assert!(edge < 1e-5, "the glow at the quad's edge is {edge}");
}

/// `horizon-haze` 4, the sea's horizon line: from inside the shell, a ray
/// that meets the solid sphere is one the sea should have covered, and where
/// the sheet's offset and its troughs dip under that sphere it does not. The dome draws the
/// horizon's air there, the ray just over the sphere's tangent, instead of a
/// sliver of air cut at the hit, which was a dark line along the horizon.
/// From outside, the cut stays: the column over the ground needs it.
#[test]
fn the_dome_under_the_horizon_is_the_horizons_air() {
    let src = include_str!("../../../assets/shaders/sky_atmosphere.wgsl").replace("\r\n", "\n");
    let dome = &src[src.find("#else\n").expect("the dome's variant")..];
    let fragment = wgsl_fn_body(dome, "fragment");
    let bend = fragment
        .find("if (inside && ground.x > 0.0) {\n        direction = horizon_ray(camera,direction,sky.center_radius.w);\n        ground = vec2<f32>(-1.0);\n    }")
        .expect("an inside ray that meets the ground takes the horizon's");
    let march = fragment
        .find("let air_hit = cloud_sphere_hit(camera,direction,sky.atmosphere.x);")
        .expect("the air's march");
    assert!(
        bend < march,
        "the ray is bent before the air is marched along it"
    );
    assert!(fragment.contains("if (ground.x > 0.0) { end = min(end, ground.x); }"));
    assert!(fragment.contains("let over_ground = !inside && ground.x > 0.0;"));
    let ray = wgsl_fn_body(&src, "horizon_ray");
    assert!(ray.contains("let dip = sqrt(max(1.0-level*level,0.0))*HORIZON_CLEAR;"));
    assert!(ray.contains("return normalize(along*level - up*dip);"));
    let clear: f32 = src
        .split("const HORIZON_CLEAR: f32 = ")
        .nth(1)
        .and_then(|rest| rest.split(';').next())
        .and_then(|v| v.parse().ok())
        .expect("HORIZON_CLEAR");
    // Just over the tangent, never past it: past it the ray would meet the
    // sphere again and march through the ground's air.
    assert!(clear > 0.9 && clear < 1.0, "HORIZON_CLEAR {clear}");
}

/// `horizon-haze` 4, under cloud and in the rain: the clouds and the rain stop
/// a sky ray at the sea's sphere, because the sheet is not in the scene's
/// depth. A pixel that is sky in the sheet's own depth too is the gap under
/// the horizon, not the sea: the clouds draw it as the sky over the horizon,
/// and the rain does not stop it at the sea.
#[test]
fn the_clouds_and_the_rain_tell_the_horizon_gap_from_the_sea() {
    let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let gap = wgsl_fn_body(&src, "sea_gap");
    assert!(gap.contains("load_depth(uv) <= 1e-7"));
    assert!(gap.contains("water_depth_at(uv*vec2<f32>(textureDimensions(water_depth))) <= 1e-7"));
    let clouds = wgsl_fn_body(&src, "clouds");
    assert!(clouds.contains("let uv = sea_gap_uv(in.uv);"));
    assert!(clouds.contains("height_fog(uv, clouds_over(uv))"));
    assert!(wgsl_fn_body(&src, "sea_gap_uv").contains("if (!sea_gap(uv)) { return uv; }"));
    for name in ["rain_far", "rain"] {
        assert!(
            wgsl_fn_body(&src, name)
                .contains("if (sea.x > 0.0 && !sea_gap(uv)) { far = min(far,sea.x); }"),
            "{name} stops a gap ray at the sea"
        );
    }
    assert!(wgsl_fn_body(&src, "rain_depth_m").contains("!sea_gap(uv)"));
    // The passes that read it have the sheet's depth bound, and it is kept
    // past the cap pass while they draw.
    let rust = include_str!("planet_water.rs");
    assert_eq!(rust.matches("(20, texture_depth_2d())").count(), 4);
    assert_eq!(rust.matches("(20, &water.depth)").count(), 4);
    // The sheet's depth is stored whenever the clouds or the rain will read
    // it (other readers, such as the rain splashes on the water, may join
    // the condition, which rustfmt then splits over lines).
    let store = rust
        .find("store: if splash_on")
        .map(|at| &rust[at..])
        .and_then(|s| s.find('{').map(|end| s[..end].to_string()))
        .expect("the sheet's depth store condition");
    assert!(store.contains("clouds_on"), "{store}");
    assert!(store.contains("water.rain_needed"), "{store}");
}

/// `dusk-sky`: seen from the ground the dome is lit on the ground's twilight,
/// not through the small planet's shadow, which kept high air lit to 34
/// degrees under and drew its edge across the sky.
#[test]
fn the_sky_near_the_ground_keeps_the_grounds_twilight() {
    let src = include_str!("../../../assets/shaders/sky_atmosphere.wgsl");
    for line in [
        "let twilight = smoothstep(-0.12,0.0,sun_height);",
        "let near_ground = 1.0-smoothstep(shell*0.3,shell,altitude);",
        "let visible_sun = mix(sun_visibility(p,sun),twilight,near_ground);",
    ] {
        assert!(src.contains(line), "missing `{line}`");
    }
    // The ground's sky light leaves over the same range (`sun_high`).
    let core = include_str!("../../pbd-core/src/sky_light.rs");
    assert!(
        core.contains("let k = smooth(-0.12, 0.0, e)"),
        "the ground's twilight moved; move the sky's with it"
    );
}

/// `water-lit`: the water's body and murk are albedos lit by the light on open
/// water, not colours drawn as they are under a day/night floor.
#[test]
fn the_water_is_lit_not_luminous() {
    let src = include_str!("../../../assets/shaders/water.wgsl");
    for line in [
        "return view.deep_color.rgb*view.water_light.rgb*light_left(eye_depth);",
        "var transmitted = mix(albedo*water_lit,scene,exp(-view_extinction()*path_length));",
        "var reflected = water_sky_radiance(water_sky_frame(reflected_ray,radial,sun_direction));",
    ] {
        assert!(src.contains(line), "missing `{line}`");
    }
    // The absorption lane's w was a night floor; it is the turbidity now
    // (`ocean-environments` B3), read only as a per-metre extinction.
    assert_eq!(
        src.matches("view.absorption.w").count(),
        1,
        "the night floor is gone; w is read once, as the turbidity"
    );
    assert!(src.contains("vec3<f32>(max(view.absorption.w,0.0))"));
}

/// One function's body in a WGSL source, from `fn name(` to its closing brace
/// at the start of a line.
fn wgsl_fn_body<'a>(src: &'a str, name: &str) -> &'a str {
    let start = src
        .find(&format!("fn {name}("))
        .unwrap_or_else(|| panic!("`fn {name}` is gone"));
    let end = src[start..]
        .find("\n}\n")
        .unwrap_or_else(|| panic!("`fn {name}` does not end"));
    &src[start..start + end]
}

/// `puff-haze`: each puff is hazed to its own distance in its own pass, writes
/// its hazed light and its own coverage to the history and its hazed coverage
/// to the puff cover, and the composite takes that cover and hazes only the
/// march. Hazed once for the texel at the nearest puff's distance, a near
/// puff's edge drew an outline over the puff behind it.
#[test]
fn each_puff_is_hazed_once_to_its_own_distance() {
    let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    assert!(src.contains("@group(3) @binding(16) var cloud_puff_cover: texture_2d<f32>;"));
    assert!(
        src.contains("@location(2) cover: vec4<f32>,"),
        "PuffOut writes the cover"
    );

    let puff = wgsl_fn_body(&src, "cloud_puff_fragment");
    let discard = puff
        .find("if (a < 0.004) { discard; }")
        .expect("the discard is on the plain coverage");
    let seen = puff
        .find("var air = cloud_air(eye, look, dist);")
        .expect("the air is measured to this puff, along this ray");
    assert!(puff.contains("let seen = a*air;"));
    assert!(
        discard < seen,
        "the distances are written wherever the puff is"
    );
    for line in [
        "out.cloud = vec4<f32>(lit*seen, a);",
        "out.cover = vec4<f32>(seen, 0.0, 0.0, a);",
    ] {
        assert!(puff.contains(line), "missing `{line}`");
    }

    let upsampled = wgsl_fn_body(&src, "cloud_upsampled");
    assert!(upsampled.contains(
        "if (view.cloud_puff_fade.w > 0.5) { cloud.w = textureLoad(cloud_puff_cover, texel, 0).r; }"
    ));

    let composite = wgsl_fn_body(&src, "clouds_over");
    let gate = composite
        .find("if (view.cloud_puff_fade.w < 0.5) {")
        .expect("the composite hazes the march alone");
    let air = composite
        .find("air = cloud_air(eye, ray.direction,")
        .expect("the march's haze is kept");
    assert!(gate < air);
    // times the share of the clouds shown (`intro-cutscene` 40)
    assert!(composite.contains("let cloud = upsampled*air*shown;"));
    assert!(
        !composite.contains("upsampled*cloud_air("),
        "the composite must not haze the puffs a second time"
    );
}

/// `space-clouds` design 2: a puff whose ray stops on a surface is faded only
/// by the share of the air in front of it that the air behind it, to that
/// surface, would also hide; with the sky behind it fades as before.
#[test]
fn a_puff_over_a_surface_fades_only_by_the_air_it_does_not_share() {
    let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let puff = wgsl_fn_body(&src, "cloud_puff_fragment");
    let to_puff = puff
        .find("var air = cloud_air(eye, look, dist);")
        .expect("the air to the puff");
    let gate = puff
        .find("if (far < CLOUD_FAR_CAP_M*0.999) {")
        .expect("only short of the far cap");
    let behind = puff
        .find("let behind = cloud_air(in.body, look, max(far - dist, 0.0));")
        .expect("the air from the puff to the ray's stop");
    let mixed = puff
        .find("air = 1.0 - (1.0 - behind)*(1.0 - air);")
        .expect("the haze scaled by the air behind");
    let seen = puff.find("let seen = a*air;").expect("the coverage seen");
    assert!(to_puff < gate && gate < behind && behind < mixed && mixed < seen);
}

/// `puff-haze` design 3a, mirrored: what the puff pass's blend states and the
/// composite make of a near puff A over a far puff B, against what the old
/// one-distance haze made. The puff pass blends both colour targets
/// premultiplied "over" (`dst' = src + (1 - src.a) dst`); the fragment writes
/// `(lit*seen, a)` and `(seen, 0, 0, a)` with `seen = a*T`; the composite lays
/// `S (1 - cover) + light` over the scene.
#[test]
fn the_puff_blend_is_the_air_over_each_puff_with_no_step() {
    // The shipped haze from the spawn, 25 degrees up (design 2): a puff
    // 800 m out keeps 0.50, one 1600 m out 0.32. Sky and puff light are
    // brightness on a 0..1 scale; the far puff is whole.
    let (sky, lit_a, lit_b, air_a, air_b, a_b) = (0.25, 0.9, 0.9, 0.50, 0.32, 1.0);
    // A puff writes nothing below the discard's coverage.
    let discard = 0.004;
    let over = |dst: f32, src: f32, src_a: f32| src + (1.0 - src_a) * dst;
    let new = |a_a: f32| -> f32 {
        let a_a = if a_a < discard { 0.0 } else { a_a };
        // Far to near, as the instances are sorted.
        let light = over(
            over(0.0, lit_b * a_b * air_b, a_b),
            lit_a * a_a * air_a,
            a_a,
        );
        let cover = over(over(0.0, a_b * air_b, a_b), a_a * air_a, a_a);
        sky * (1.0 - cover) + light
    };
    let old = |a_a: f32| -> f32 {
        let a_a = if a_a < discard { 0.0 } else { a_a };
        // One haze for the texel, at the nearest distance any puff wrote.
        let air = if a_a > 0.0 { air_a } else { air_b };
        let light = over(lit_b * a_b, lit_a * a_a, a_a) * air;
        let cover = over(a_b, a_a, a_a) * air;
        sky * (1.0 - cover) + light
    };
    let b_alone = sky * (1.0 - a_b * air_b) + lit_b * a_b * air_b;
    let a_alone = sky * (1.0 - air_a) + lit_a * air_a;

    // At the near puff's edge, just inside and just outside its footprint.
    let (inside, outside) = (discard * 1.01, discard * 0.99);
    assert!(
        (new(inside) - new(outside)).abs() < 0.002,
        "no step at the edge"
    );
    assert!((new(outside) - b_alone).abs() < 1e-6);
    assert!(
        (old(inside) - old(outside)).abs() > 0.1,
        "the old haze stepped there: {} against {}",
        old(inside),
        old(outside)
    );
    // Inside a whole near puff it is the near puff alone, as the old haze
    // drew it, and nothing of the far one comes through.
    assert!((new(1.0) - a_alone).abs() < 1e-6);
    assert!((new(1.0) - old(1.0)).abs() < 1e-6);
    // And from the edge inward it moves smoothly between the two.
    let mut last = new(inside);
    for k in 1..=100 {
        let next = new(inside + (1.0 - inside) * k as f32 / 100.0);
        assert!((next - last).abs() < 0.01, "a step inside the puff");
        last = next;
    }
}

/// `water.wgsl` as Bevy's composer hands it to naga, single-sampled: its
/// three imports replaced by those modules' items and the `MULTISAMPLED`
/// branches taken as off. `water-lit` 3.4: the pieces tested on their own
/// passed with a helper the module calls deleted from it; this is the whole
/// file, with every entry point its pipelines name.
pub(crate) fn water_source() -> String {
    let water = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let clouds: String = include_str!("../../../assets/shaders/clouds.wgsl")
        .lines()
        .filter(|line| !line.starts_with("#define_import_path"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut out = String::new();
    // Inside `#ifdef MULTISAMPLED` (skipped) or its `#else` (kept).
    let mut skipping = false;
    for line in water.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("#import pbd::clouds::") {
            out.push_str(&clouds);
        } else if trimmed.starts_with("#import pbd::sea::") {
            out.push_str(&sea_source());
        } else if trimmed.starts_with("#import pbd::sun_shadow::") {
            out.push_str(&sun_shadow_source());
        } else if trimmed.starts_with("#import pbd::beam::") {
            out.push_str(&beam_light_source());
        } else if trimmed == "#ifdef MULTISAMPLED" {
            skipping = true;
        } else if trimmed == "#else" || trimmed == "#endif" {
            skipping = false;
        } else if trimmed.starts_with('#') {
            panic!("water.wgsl has a directive this splice does not know: {trimmed}");
        } else if !skipping {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

#[test]
fn the_water_shader_compiles_with_the_entry_points_its_pipelines_name() {
    let entries = validated_entry_points("water.wgsl", &water_source());
    for entry in [
        "vertex",
        "fragment",
        "vertex_flowing",
        "flowing_depth",
        "compose",
        "lens",
        "lens_mist_pass",
        "cloud_march_pass",
        "cloud_resolve",
        "clouds",
        "cloud_puff_vertex",
        "cloud_puff_fragment",
        "rain",
        "rain_half",
        "rain_compose",
        "overlay",
    ] {
        assert!(
            entries.iter().any(|name| name == entry),
            "water.wgsl declares {entries:?}, and a water pipeline asks for `{entry}`"
        );
    }
}

/// `cascade-perf`: the flowing water's depth pre-pass discards exactly what
/// its shading does before any shading (one function for both), so the
/// shading, testing against that depth and writing none, draws the same
/// nearest face as when it wrote its own; and no discard is left in
/// `fragment` that the pre-pass does not make, bar the ones it repeats.
#[test]
fn the_flowing_water_s_depth_pre_pass_hides_what_its_shading_hides() {
    let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let depth = wgsl_fn_body(&src, "flowing_depth");
    assert!(
        depth.contains("if (water_hidden(in)) { discard; }"),
        "{depth}"
    );
    let fragment = wgsl_fn_body(&src, "fragment");
    let first = fragment.find("discard").expect("a discard");
    let call = fragment
        .find("if (water_hidden(in)) { discard; }")
        .expect("the shared test");
    assert!(call < first + 40, "a discard before the shared test");
    // What `fragment` still discards later is the shared test's own
    // conditions over again (the scene in front, the back of a face from
    // dry air): nothing the pre-pass would have kept.
    let later: Vec<&str> = fragment[call + 40..]
        .lines()
        .filter(|l| l.contains("discard"))
        .map(str::trim)
        .collect();
    assert_eq!(
        later,
        [
            "if (own_depth > in.clip.z + 1e-6) { discard; }",
            "if (below && view.fx.y < 0.25) { discard; }"
        ]
    );
    let cpu = include_str!("planet_water.rs");
    assert!(cpu.contains("depth_write_enabled: matches!(pass, Pass::Cap | Pass::FlowingDepth),"));
}

/// `rain-under-water`: the rain is in the air. From a camera under the sea
/// both rain renderers draw nothing (what the eye sees of the air through the
/// surface is the sheet's), and the CPU does not run the rain passes there.
#[test]
fn the_rain_volume_is_not_drawn_under_the_sea() {
    let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    assert!(src.contains("fn rain_under_water() -> bool { return view.fx.y > 0.75; }"));
    assert!(
        wgsl_fn_body(&src, "rain_far")
            .contains("if (range <= 0.0 || rain_under_water()) { return 0.0; }"),
        "the small rain gathers under the sea"
    );
    assert!(
        wgsl_fn_body(&src, "rain").contains(
            "if (range <= 0.0 || rain_under_water()) { return vec4<f32>(scene + glow,1.0); }"
        ),
        "the full-size rain draws under the sea"
    );
    let cpu = include_str!("planet_water.rs");
    let start = cpu.find("let rain_needed = map.is_some()").unwrap();
    let gate = &cpu[start..start + cpu[start..].find(';').unwrap()];
    assert!(
        gate.contains("&& state <= 0.75"),
        "the rain passes run under the sea"
    );
}

/// `dry-holes` design 10 (owner, 2026-11-19: "It shouldn't shade dry holes
/// at all"): a terrain face whose column holds no water over it writes
/// nought to the scene's alpha, every other one writes one, and the water's
/// compose takes a pixel for wet (the sea's murk and wobble) only as far as
/// that alpha says, for an eye not under the water. A pit dug under the
/// sea's level was taken for sea by the compose's sphere test alone. The
/// half-size reflections' compose adds colour only, so the alpha survives it.
#[test]
fn a_dry_face_is_not_seen_through_the_sea() {
    let surface = include_str!("../../../assets/shaders/planet_surface.wgsl").replace("\r\n", "\n");
    assert!(surface.contains("var<private> water_over: f32 = 1.0;"));
    let terrain = wgsl_fn_body(&surface, "shade_terrain");
    let decided = terrain
        .find("if input.slot != 0u && water_depth <= 0. { water_over = 0.0; }")
        .expect("the column's dry answer is not written");
    let depth = terrain
        .find("let water_depth = max(water_surface - length(input.position), 0.);")
        .expect("the submerged branch's depth is gone");
    assert!(depth < decided, "decided before the column's depth");
    let finish = wgsl_fn_body(&surface, "finish");
    assert!(finish.contains("return vec4(color, water_over);"));
    assert!(finish.contains("return vec4(color,water_over);"));
    assert!(
        !finish.contains("return vec4(color,1.)") && !finish.contains("return vec4(color, 1.0)"),
        "a terrain colour ignores the column"
    );
    let water = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let compose = wgsl_fn_body(&water, "compose");
    let masked = compose.find("wet *= mask;").unwrap();
    let gated = compose
        .find("if (!sky && !under) { wet *= step(0.999, scene.a); }")
        .expect("the compose wets a dry face");
    let used = compose.find("if (wet > 0.0 && view.fx.x > 0.0)").unwrap();
    assert!(
        masked < gated && gated < used,
        "gated before the wobble and murk"
    );
    let reflect = include_str!("planet_reflect.rs");
    assert!(
        reflect.contains("write_mask: ColorWrites::COLOR,"),
        "the reflections' compose writes the alpha"
    );
}

/// `ocean-environments` B21 (owner, 2026-11-16: "do we really need SSR from
/// bottom of the water?"): the surface seen from below is Snell's window and
/// the murk, never a mirror of the scene under the water, at any REFLECTIONS
/// level. Neither the sheet's from-below path nor the composite's stand-in
/// for the clipped sheet reads the screen history, and the ceiling is the
/// murk shaded by at most `CEILING_SHADE` either way.
#[test]
fn the_underside_of_the_water_never_mirrors() {
    let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    assert!(
        !src.contains("fn under_mirror("),
        "the under-water mirror is back"
    );
    let fragment = wgsl_fn_body(&src, "fragment");
    let below = &fragment[fragment
        .find("    if (below) {\n")
        .expect("the from-below path")..];
    let below = &below[..below.find("\n    }\n").expect("its end")];
    for read in ["sea_ssr", "ssr_history", "reflect("] {
        assert!(!below.contains(read), "the underside reads `{read}`");
    }
    assert!(below.contains("ceiling = under_ceiling(deep, -look, normal, radial);"));
    let compose = wgsl_fn_body(&src, "compose");
    for read in ["sea_ssr", "ssr_history"] {
        assert!(!compose.contains(read), "the composite reads `{read}`");
    }
    assert!(compose.contains("color = mix(deep, through, smoothstep(0.55,0.75,ray_d_up));"));
    let ceiling = wgsl_fn_body(&src, "under_ceiling");
    assert!(ceiling.contains(
        "return deep*(1.0 + clamp(tilt*CEILING_TILT_GAIN, -CEILING_SHADE, CEILING_SHADE));"
    ));
    assert!(src.contains("const CEILING_SHADE: f32 = 0.12;"));
}

/// `dusk-clouds` design 1-2: the shaders light a cloud by the core's sun and
/// sky, number for number, the puffs and the march alike.
#[test]
fn clouds_are_lit_by_the_cores_sun_and_sky() {
    let clouds = include_str!("../../../assets/shaders/clouds.wgsl").replace("\r\n", "\n");
    // Named apart from the terrain's, which share a module with them in
    // the planet surface's test build.
    sun_constants_match(
        &clouds
            .replace("CLOUD_TAU_M", "SKY_TAU_M")
            .replace("CLOUD_TAU", "SKY_TAU")
            .replace("CLOUD_SUN_NOW", "SUN_NOW")
            .replace("CLOUD_SUN_NORM", "SUN_NORM"),
    );
    use pbd_core::sky_light as core;
    let vec_of = |name: &str| -> Vec<f32> {
        let at = clouds
            .find(&format!("const {name} = vec"))
            .unwrap_or_else(|| panic!("{name} is gone from clouds.wgsl"));
        let rest = &clouds[at..];
        let open = rest.find('(').unwrap() + 1;
        let close = rest.find(')').unwrap();
        rest[open..close]
            .split(',')
            .map(|x| x.trim().parse().unwrap())
            .collect()
    };
    for (name, rows) in [
        ("CLEAR", core::CLOUD_SKY_CLEAR),
        ("OVERCAST", core::CLOUD_SKY_OVERCAST),
    ] {
        for (row, part) in ["NIGHT", "HORIZON", "ZENITH"].iter().enumerate() {
            assert_eq!(
                vec_of(&format!("CLOUD_SKY_{name}_{part}")),
                rows[row].to_vec(),
                "{name} {part}"
            );
        }
    }
    assert_eq!(
        vec_of("CLOUD_SKY_TWILIGHT"),
        core::CLOUD_SKY_TWILIGHT.to_vec()
    );
    assert_eq!(vec_of("CLOUD_SKY_RISE"), core::CLOUD_SKY_RISE.to_vec());
    assert!(clouds.contains(&format!("const CLOUD_SUN_LIFT = {};", core::CLOUD_SUN_LIFT)));
    assert!(clouds.contains(&format!(
        "const CLOUD_SUN_TOP_M = {:.1};",
        core::CLOUD_SUN_TOP_M
    )));
    let light = wgsl_fn_body(&clouds, "cloud_light");
    assert!(
        light.contains("let sun_colour = cloud_sunlight(elevation, length(p) - layer.cells.w);")
    );
    assert!(light.contains("let sky = cloud_sky_light(elevation, local.x);"));
    let water = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let puff = wgsl_fn_body(&water, "cloud_puff_fragment");
    assert!(puff.contains("let sun_colour = cloud_sunlight(elevation, r - view.planet_center.w);"));
    assert!(puff.contains("let sky = cloud_sky_light(elevation, puff.layer.z);"));
}

/// `dusk-clouds` design 3: under the puffs, with the sky behind, the scene
/// is hidden by the puffs' own coverage and the air adds the sky's light
/// without its stars.
#[test]
fn cloud_hides_the_stars() {
    let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let composite = wgsl_fn_body(&src, "clouds_over");
    for line in [
        "let upsampled = cloud_upsampled(uv, far, &at, &own);",
        "if (view.cloud_puff_fade.w > 0.5 && far >= CLOUD_FAR_CAP_M*0.999 && own > cloud.w) {",
        "let air_light = sky_without_stars(uv, scene);",
        "behind = scene*(1.0-own) + cloud.rgb + air_light*(own - cloud.w);",
    ] {
        assert!(composite.contains(line), "missing `{line}`");
    }
    let sky = wgsl_fn_body(&src, "sky_without_stars");
    assert!(sky.contains("let px = 3.0/vec2<f32>(textureDimensions(scene_color));"));
    assert!(sky.contains("if (load_depth(at) > 1e-7) { continue; }"));
    assert!(sky.contains("if (l < best_l) { best = c; best_l = l; }"));
}

/// `wall-foot-speckle`: the lamp bake and the sun bounce are sampled half a
/// metre off a face, and a floor's sample sits exactly on a whole layer. In
/// f32 at the game's radius it lands either side of that layer from point to
/// point, which flipped `floor` between the layer under the floor and the one
/// over it and drew dark speckle along every wall's foot. Both samplers take
/// the altitude through `sample_layer`, and every floor sample lies within its
/// snap.
#[test]
fn a_floor_reads_one_layer_of_baked_light() {
    let src = include_str!("../../../assets/shaders/planet_surface.wgsl").replace("\r\n", "\n");
    assert!(src.contains("const LAYER_SNAP_M: f32 = 0.01;"));
    let snap = 0.01_f32;
    let helper = wgsl_fn_body(&src, "sample_layer");
    assert!(helper.contains("select(alt, whole, abs(alt - whole) < LAYER_SNAP_M)"));
    for name in ["lamp_near", "bounce_near"] {
        let body = wgsl_fn_body(&src, name);
        assert!(
            body.contains(
                "let alt = sample_layer(length(q) - params.settings.x - COLUMN_BASE_M - 0.5);"
            ),
            "`{name}` samples its layer without the snap"
        );
    }
    // Floor points on a patch round a direction, at whole altitudes, built in
    // f64 and cast as an interpolated vertex position is, then measured in
    // f32 as the shader measures them.
    let radius = 4_800.0_f32;
    let base = pbd_core::column::BASE_M as f32;
    let (mut below, mut above, mut worst) = (0usize, 0usize, 0.0_f32);
    for h in [0.0_f64, 1.0, 2.0, 7.0, 31.0] {
        for i in 0..400 {
            let a = 0.4 + i as f64 * 1.3e-5;
            let b = -0.9 + (i * 7 % 400) as f64 * 1.1e-5;
            let dir = bevy::math::DVec3::new(a.cos() * b.cos(), a.sin() * b.cos(), b.sin());
            let p = (dir * (radius as f64 + h)).as_vec3();
            let up = p.normalize();
            let q = p + up * 0.5;
            let alt = q.length() - radius - base - 0.5;
            let whole = (h as f32) - base;
            if alt < whole {
                below += 1;
            } else {
                above += 1;
            }
            worst = worst.max((alt - whole).abs());
        }
    }
    assert!(
        below > 0 && above > 0,
        "the floor's sample did not straddle its layer ({below} below, {above} above)"
    );
    assert!(
        worst < snap * 0.25,
        "a floor's sample lies {worst} m off its layer"
    );
}

/// `flora-v2` design 5: the shader's plant season is `pbd_core::flora`'s,
/// read off the shipped file: the same four pairs of numbers.
#[test]
fn the_plants_season_is_the_cores() {
    let src = include_str!("../../../assets/shaders/planet_surface.wgsl");
    use pbd_core::flora::{SEASON_BARE, SEASON_STRAW, SEASON_TROPIC, SEASON_TURN};
    for (name, pair) in [
        ("SEASON_TROPIC", SEASON_TROPIC),
        ("SEASON_TURN", SEASON_TURN),
        ("SEASON_BARE", SEASON_BARE),
        ("SEASON_STRAW", SEASON_STRAW),
    ] {
        let at = src
            .find(&format!("const {name} = vec2<f32>("))
            .unwrap_or_else(|| panic!("{name} is gone from planet_surface.wgsl"));
        let rest = &src[at..];
        let open = rest.find('(').unwrap() + 1;
        let close = rest.find(')').unwrap();
        let v: Vec<f32> = rest[open..close]
            .split(',')
            .map(|x| x.trim().parse().unwrap())
            .collect();
        assert_eq!(v, pair.to_vec(), "{name}");
    }
    // The fallen leaves' four edges and their midwinter share (design 9.4).
    let at = src
        .find("const SEASON_LITTER = vec4<f32>(")
        .expect("SEASON_LITTER is gone from planet_surface.wgsl");
    let rest = &src[at..];
    let litter: Vec<f32> = rest[rest.find('(').unwrap() + 1..rest.find(')').unwrap()]
        .split(',')
        .map(|x| x.trim().parse().unwrap())
        .collect();
    assert_eq!(litter, pbd_core::flora::SEASON_LITTER.to_vec());
    assert!(src.contains(&format!(
        "const LITTER_WINTER: f32 = {:?};",
        pbd_core::flora::LITTER_WINTER
    )));
    // The hemisphere flip and the tropics' fade are the core's too.
    let body = wgsl_fn_body(src, "season_at");
    assert!(body.contains("select(0.0, 0.5, radial.y < 0.0)"));
    assert!(body.contains("smoothstep(SEASON_TROPIC.x, SEASON_TROPIC.y, abs(radial.y))"));
}

/// `flora-v2` design 2: every clutter piece dithers out at the edge of the
/// clutter reach, in `dropped`; the plants' cut-outs are there too.
#[test]
fn the_plants_dither_out_and_cut_out_in_dropped() {
    let src = include_str!("../../../assets/shaders/planet_surface.wgsl");
    let body = wgsl_fn_body(src, "dropped");
    for line in [
        "if code == TUFT_CODE && !tuft_on(input.uv) { return true; }",
        "if code == FERN_CODE && fern_cut(input.uv) { return true; }",
        // Leaving at the reach's edge by the trees' time fade (`flora-v2`
        // 13.3: a fade is a moment in time, never a place).
        "let edge = params.clutter.x - 2.0 - 0.5*max(params.clutter.y, 0.0);",
        "let was = distance(input.position, params.tree_fade[0].xyz) < edge;",
        "let now = distance(input.position, params.tree_fade[1].xyz) < edge;",
    ] {
        assert!(body.contains(line), "dropped no longer says `{line}`");
    }
    assert!(wgsl_fn_body(src, "shadow_fragment").contains("dropped(input)"));
}

/// `flora-v2` design 9.2 and 9.6: the shader's plant detail and fruit
/// palette are `pbd_core::flora`'s, and the cap under a tree is found by the
/// visibility pass's own tree rule, line for line.
#[test]
fn the_mockups_plants_are_the_cores() {
    use pbd_core::flora::{FRUIT_RAMPS, LEAF_DETAIL, SOLID_DETAIL};
    let src = include_str!("../../../assets/shaders/planet_surface.wgsl");
    assert!(src.contains(&format!("const LEAF_DETAIL: f32 = {LEAF_DETAIL:?};")));
    assert!(src.contains(&format!("const SOLID_DETAIL: f32 = {SOLID_DETAIL:?};")));
    let body = wgsl_fn_body(src, "fruit_ramp");
    for (k, ramp) in FRUIT_RAMPS.iter().enumerate() {
        let line = format!(
            "return vec3(0x{:06x}u, 0x{:06x}u, 0x{:06x}u);",
            ramp[0], ramp[1], ramp[2]
        );
        assert!(body.contains(&line), "fruit {k}: `{line}`");
    }
    let visibility = include_str!("../../../assets/shaders/planet_visibility.wgsl");
    let rule = wgsl_fn_body(src, "stands_tree");
    for line in rule
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("let ") || l.starts_with("if "))
    {
        assert!(
            visibility.contains(line),
            "the visibility pass's tree rule has no `{line}`"
        );
    }
}

/// `weather-rain` 7: the height fog in the rain volume's place rides the
/// clouds' composite (no pass of its own), takes no branch while its lane is
/// zero (RAIN SHADOW on, or no rain), measures height along the body's own up
/// from the reference level, and stops where the volume would have.
#[test]
fn the_height_fog_rides_the_clouds_composite() {
    let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let entry = wgsl_fn_body(&src, "clouds");
    // A pixel in the sea's horizon gap reads the sky over it (`horizon-haze`
    // 4); every other pixel is its own.
    assert!(entry.contains("let uv = sea_gap_uv(in.uv);"));
    assert!(entry.contains("height_fog(uv, clouds_over(uv))"));
    let fog = wgsl_fn_body(&src, "height_fog");
    for line in [
        "if (sigma0 <= 0.0) { return color; }",
        "let far = rain_far(uv);",
        "let ha = max((length(eye) - ground)/fall, -HEIGHT_FOG_DEEPEST);",
        "let hb = max((length(eye + ray.direction*far) - ground)/fall, -HEIGHT_FOG_DEEPEST);",
        "if (abs(dh) > 1e-3) { mean = (exp(-ha) - exp(-hb))/dh; }",
        "return color*kept + tint*(1.0 - kept);",
    ] {
        assert!(fog.contains(line), "missing `{line}`");
    }
}

/// `flora-v2` 12.11: both passes' tree rules and the clutter rule leave a
/// cell water stands on (`FLOODED_BIT`) bare.
#[test]
fn nothing_grows_where_water_stands() {
    assert_eq!(pbd_core::flora::FLOODED_BIT, 25);
    let visibility = include_str!("../../../assets/shaders/planet_visibility.wgsl");
    let surface = include_str!("../../../assets/shaders/planet_surface.wgsl");
    let trees = "if ((cell.metadata.y >> 24u) & 3u) != 0u { return false; }";
    assert!(wgsl_fn_body(visibility, "has_nearby_foliage").contains(trees));
    assert!(wgsl_fn_body(surface, "stands_tree").contains(trees));
    assert!(
        wgsl_fn_body(visibility, "has_clutter")
            .contains("if ((cell.metadata.y >> 25u) & 1u) == 1u { return false; }")
    );
}

/// `underwater-shafts`: the shafts seen from under the water are sampled at
/// the same distances along every ray, laid over the shafts' own reach, and
/// the scene's distance only clips the march. A march spread over the scene's
/// distance put neighbouring pixels on unrelated parts of the shaft pattern
/// wherever the depth stepped, and drew the scene's outline into the light.
#[test]
fn the_underwater_shafts_are_sampled_by_their_reach_not_the_scene() {
    let src = include_str!("../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
    let shafts = wgsl_fn_body(&src, "shafts");
    for line in [
        "let reach = view.under.y;",
        "let steps = 16;",
        "let d = min(reach*u*u, lo + 0.5*weight);",
        "let lo = reach*u0*u0;",
        "let stretch = reach*(u1*u1 - u0*u0);",
        "if (lo >= dist) { break; }",
        "let weight = clamp(dist - lo, 0.0, stretch);",
        "SHAFT_MEAN, smoothstep(0.8, 2.5, weight));",
        "gathered += bright*light_left(depth)*exp(-extinction*d)*weight;",
    ] {
        assert!(shafts.contains(line), "missing `{line}`");
    }
    assert!(
        !shafts.contains("min(dist"),
        "the shafts' march is spread over the scene's distance again"
    );
}

/// `swim.wgsl` (`fish-behaviour` design 8): the body wave module validates
/// as naga reads it, and `swim_vertex.wgsl` imports what it defines.
#[test]
fn the_body_wave_module_compiles_and_the_school_vertex_stage_imports_it() {
    let module: String = include_str!("../../../assets/shaders/swim.wgsl")
        .lines()
        .filter(|line| !line.starts_with("#define_import_path"))
        .collect::<Vec<_>>()
        .join("\n");
    validated_entry_points("swim.wgsl", &module);
    let vertex = include_str!("../../../assets/shaders/swim_vertex.wgsl");
    assert!(vertex.contains("#import pbd::swim::{SwimRow, swim_body, swim_params, swim_tint}"));
    assert!(module.contains("fn swim_body(") && module.contains("struct SwimRow"));
    assert!(module.contains("fn swim_params(") && module.contains("fn swim_tint("));
    // `baked-models` design 7: the creature's wave and tint are its field
    // row's tenth and eleventh vec4s, as `FieldRow` packs them and
    // `field_lit.wgsl`'s `Field` declares them.
    assert!(vertex.contains("@binding(104)") && vertex.contains("array<vec4<f32>, 14>"));
    assert!(vertex.contains("field_row.v[9]") && vertex.contains("field_row.v[10]"));
    let lit = include_str!("../../../assets/shaders/field_lit.wgsl");
    let field = &lit[lit.find("struct Field {").unwrap()..];
    let field = &field[..field
        .find(
            "
}",
        )
        .unwrap()];
    let members: Vec<&str> = field
        .lines()
        .map(str::trim)
        .filter(|l| l.ends_with(',') && !l.starts_with("//"))
        .collect();
    assert_eq!(members.len(), 11, "{members:?}");
    assert!(members[7].starts_with("swim:") && members[8].starts_with("tint:"));
    // `hammers` design 0: a struck piece's noise cutaway, the twelfth.
    assert!(members[9].starts_with("build:"));
    // `intro-cutscene` design 31: over a world, its sun and the city's glow,
    // the thirteenth and fourteenth.
    assert!(members[10].starts_with("aloft: array<vec4<f32>, 2>"));
    assert!(members[2].starts_with("fade:"));
    assert_eq!(crate::field_light::FIELD_ROW_VEC4S, 14);
    // The attributes it reads are the ones `FieldLit::specialize` lays out.
    for location in [
        "@location(10) swim_axes",
        "@location(11) swim_wave",
        "@location(12) swim_up",
    ] {
        assert!(
            vertex.contains(location),
            "swim_vertex.wgsl lost `{location}`"
        );
    }
    assert!(
        vertex.contains("@binding(106)"),
        "the table's binding moved"
    );
}

/// `intro-cutscene` design 41 (owner: "tree sizes inconsitent"): the card
/// draw stands a tree at its own size whatever level its record is; nothing
/// between the tree's frame and its cards reads the partition's bands.
#[test]
fn a_tree_is_its_own_size_at_every_level() {
    let src = include_str!("../../../assets/shaders/planet_surface.wgsl").replace("\r\n", "\n");
    let start = src
        .find("material = IMPOSTOR_CODE;")
        .expect("the card draw's tree frame");
    let end = start + src[start..].find("let to_eye = ").expect("the card draw");
    let sizing = &src[start..end];
    assert!(
        sizing.contains("let half_w = kit_f(t.header + 5u)*0.5*t.size;")
            && sizing.contains("let tall = t.size;"),
        "the cards are sized by the tree alone:\n{sizing}"
    );
    assert!(
        !sizing.contains("band_t(") && !sizing.contains("grown"),
        "the cards' size reads the partition:\n{sizing}"
    );
}

/// `intro-cutscene` design 41: the far forest's lattice is one text in both
/// passes, and its icosahedron is `pbd_core`'s, vertex for vertex and face
/// for face.
#[test]
fn the_far_forest_lattice_is_one_text() {
    let block = |src: &str| -> String {
        let src = src.replace("\r\n", "\n");
        let start = src
            .find("// ---- `intro-cutscene` design 41: the far forest's lattice.")
            .expect("the far forest's lattice");
        let end = src[start..]
            .find("// ---- end of the far forest's lattice ----")
            .expect("its end");
        src[start..start + end].to_string()
    };
    let visibility = block(include_str!(
        "../../../assets/shaders/planet_visibility.wgsl"
    ));
    let surface = block(include_str!("../../../assets/shaders/planet_surface.wgsl"));
    assert_eq!(
        visibility, surface,
        "the two passes' far forest lattices differ"
    );
    let (vertices, faces) = pbd_core::topology::icosahedron();
    let a = vertices[1].x;
    let b = vertices[1].y;
    assert!(
        visibility.contains(&format!("const ICO_A: f32 = {a:.7};")),
        "ICO_A is not {a:.7}"
    );
    assert!(
        visibility.contains(&format!("const ICO_B: f32 = {b:.7};")),
        "ICO_B is not {b:.7}"
    );
    let name = |x: f32| {
        if x == 0.0 {
            "0.0"
        } else if (x - a).abs() < 1e-6 {
            "ICO_A"
        } else if (x + a).abs() < 1e-6 {
            "-ICO_A"
        } else if (x - b).abs() < 1e-6 {
            "ICO_B"
        } else {
            assert!((x + b).abs() < 1e-6, "{x}");
            "-ICO_B"
        }
    };
    let flat = visibility.split_whitespace().collect::<String>();
    let mut verts = String::new();
    for v in &vertices {
        verts.push_str(&format!("vec3({},{},{}),", name(v.x), name(v.y), name(v.z)));
    }
    assert!(
        flat.contains(verts.trim_end_matches(',')),
        "the shader's icosahedron is not pbd_core's: {verts}"
    );
    let mut table = String::new();
    for f in faces {
        table.push_str(&format!("vec3({}u,{}u,{}u),", f[0], f[1], f[2]));
    }
    assert!(
        flat.contains(table.trim_end_matches(',')),
        "the face table is not ICOSAHEDRON_FACES"
    );
}

/// The shader's ownership rule, transcribed: every finest lattice point is
/// one coarse record's, once, at every level the far forest covers.
#[test]
fn every_far_tree_has_one_record() {
    let src = include_str!("../../../assets/shaders/planet_visibility.wgsl");
    for line in [
        "let a = 2*dq + dr;",
        "let b = dq + 2*dr;",
        "let c = dr - dq;",
        "return a <= 2*h && b <= 2*h && c <= 2*h && a > -2*h && b > -2*h && c > -2*h;",
    ] {
        assert!(src.contains(line), "far_owns no longer says `{line}`");
    }
    fn owns(dq: i32, dr: i32, h: i32) -> bool {
        let (a, b, c) = (2 * dq + dr, dq + 2 * dr, dr - dq);
        a <= 2 * h && b <= 2 * h && c <= 2 * h && a > -2 * h && b > -2 * h && c > -2 * h
    }
    for h in [1, 2, 4] {
        let step = 2 * h;
        for q in -12..12 {
            for r in -12..12 {
                let mut owners = 0;
                for i in -8..8 {
                    for j in -8..8 {
                        let (dq, dr): (i32, i32) = (q - i * step, r - j * step);
                        if dq.abs() <= 2 * h && dr.abs() <= 2 * h && owns(dq, dr, h) {
                            owners += 1;
                        }
                    }
                }
                assert_eq!(owners, 1, "({q}, {r}) at h {h} has {owners} records");
            }
        }
        let mut count = 0;
        for dq in -2 * h..=2 * h {
            for dr in -2 * h..=2 * h {
                count += i32::from(owns(dq, dr, h));
            }
        }
        assert_eq!(count, step * step, "a record at h {h} covers {count}");
    }
}

/// The far forest's roll is the foliage roll: `has_nearby_foliage`'s lines
/// on the record's word and the tree's id.
#[test]
fn the_far_roll_is_the_foliage_roll() {
    let src = include_str!("../../../assets/shaders/planet_visibility.wgsl").replace("\r\n", "\n");
    let at = src
        .find("fn far_tree_rolls(id: u32, word: u32) -> bool {")
        .expect("far_tree_rolls");
    let body = &src[at..at + src[at..].find("\n}\n").unwrap()];
    for line in [
        "let roll = hash(cell.spare.x) & 0xffu;",
        "let material = cell.metadata.y & 0xffu;",
        "let back = ((cell.metadata.y >> BEACH_BACK_BIT) & 1u) == 1u;",
        "let biome = tree_biome(cell.metadata.y);",
        "let entry = params.plant_means[min(biome, 7u)].w;",
        "let density = tree_line_density((entry >> 16u) & 0xffu, cell.metadata.y);",
        "let grass = material==2u || material==3u || material==7u;",
        "let sand = ((entry >> 24u) & 1u) == 1u && (material==1u || (back && material==4u));",
        "let pine = ((entry >> 25u) & 1u) == 1u && material==6u;",
        "let tree = (grass||sand||pine) && roll < density;",
        "let standing = tree && !tree_felled(cell.spare.x);",
    ] {
        assert!(
            src.contains(line),
            "has_nearby_foliage no longer says `{line}`"
        );
        let far = line
            .replace("cell.spare.x", "id")
            .replace("cell.metadata.y", "word");
        assert!(body.contains(&far), "far_tree_rolls lacks `{far}`");
    }
}
