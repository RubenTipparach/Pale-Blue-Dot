//! A world built ahead while another is live (`intro-cutscene` design 27):
//! a build under a `Pin` reads the pinned world on its threads, so it is the
//! same planet, record for record, as one built after switching the live
//! planet to that world. In a process of its own, since the chosen
//! generator is global.

use bevy::math::Vec3;
use pbd_app::config::{ColumnSettings, ScatterSettings};
use pbd_app::planet::{
    Pin, PreparedPlanet, TILESETS, generator_version, planet_radius, set_biome_sheets,
    switch_generator,
};

#[test]
fn a_pinned_build_is_the_world_switched_to() {
    let (columns, scatter) = (ColumnSettings::default(), ScatterSettings::default());
    let near = Vec3::new(0.3, 0.8, -0.5).normalize();
    let edits = pbd_core::edits::Edits::default();
    // some other world's sheets, so the pin's sheets are read too
    let sheets: [&str; 8] = std::array::from_fn(|k| TILESETS[(k * 3 + 1) % TILESETS.len()]);
    let home = generator_version();
    // Sequoia (7,200 m, level 12) built while Tenebris is live
    let pinned = {
        let pin = Pin::new(1003, Some(sheets), None, None).expect("carried");
        let _in = pin.enter();
        assert_eq!(generator_version(), 1003);
        assert_eq!(planet_radius(), 7_200.0);
        PreparedPlanet::build(near, &columns, &scatter, &edits).digest()
    };
    // the live planet never moved
    assert_eq!(generator_version(), home);
    assert_eq!(planet_radius(), 4_800.0);
    // the same world, switched to as the cutscene did before
    switch_generator(1003).expect("carried");
    set_biome_sheets(Some(sheets));
    pbd_core::settlement::ground::install(None);
    pbd_core::roads::install_cleared(None);
    let switched = PreparedPlanet::build(near, &columns, &scatter, &edits).digest();
    assert_eq!(pinned, switched, "a pinned build is the world switched to");
}
