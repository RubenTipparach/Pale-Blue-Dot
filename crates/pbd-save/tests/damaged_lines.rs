//! Measurement instrument: lists every line of a save log that the reader
//! cannot parse, with its line number, kind (first word) and text.
//! `PBD_LOG=<path to edits.v1.log> cargo test -p pbd-save --test damaged_lines -- --ignored --nocapture`

#[test]
#[ignore = "instrument: needs PBD_LOG"]
fn list_damaged_lines() {
    let path = std::env::var("PBD_LOG").expect("PBD_LOG");
    let text = std::fs::read_to_string(path).unwrap();
    let mut kinds = std::collections::BTreeMap::<String, usize>::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || pbd_save::format::parse_entry(line).is_some() {
            continue;
        }
        let kind = line
            .split_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ");
        *kinds.entry(kind.clone()).or_default() += 1;
        let shown: String = line.chars().take(300).collect();
        println!("DAMAGED {}: [{kind}] {shown}", n + 1);
    }
    println!("KINDS {kinds:?}");
}
