//! The bake step (`baked-models` design 3): writes every baked model's files
//! under `assets/models/` from the builders. Run from anywhere:
//!
//! `cargo run --profile fast -p pbd-app --example bake_models`

fn main() {
    let settings = pbd_core::husbandry::HusbandrySettings::default();
    let (glb, ron) = pbd_app::husbandry::baked::bake(&settings);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let glb_path = root.join(pbd_app::husbandry::baked::GLB_PATH);
    std::fs::create_dir_all(glb_path.parent().expect("a folder")).expect("the herd's folder");
    std::fs::write(&glb_path, &glb).expect("herd.glb");
    std::fs::write(root.join(pbd_app::husbandry::baked::RON_PATH), ron).expect("herd.ron");
    println!("herd: {} bytes", glb.len());
    use pbd_app::fish::bodies::baked as fish;
    let (glb, ron) = fish::bake();
    let glb_path = root.join(fish::GLB_PATH);
    std::fs::create_dir_all(glb_path.parent().expect("a folder")).expect("the fish's folder");
    std::fs::write(&glb_path, &glb).expect("bodies.glb");
    std::fs::write(root.join(fish::RON_PATH), ron).expect("bodies.ron");
    println!("fish: {} bytes", glb.len());
}
