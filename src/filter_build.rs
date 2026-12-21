// Writes only bundled rule tables; runtime updates use the same pure translator.
use crate::filter_rules::{collect, cosmetic_site_exceptions, engine};
use std::{fs, path::Path};

pub fn compile(out: &Path) {
    let mut network = String::new();
    let mut popups = String::new();
    let mut leave_style = String::new();
    for path in [
        "assets/filters/easylist.txt",
        "assets/filters/easyprivacy.txt",
    ] {
        println!("cargo:rerun-if-changed={path}");
        let source = fs::read_to_string(path).expect("missing bundled filter source");
        assert!(source.starts_with("[Adblock") && source.lines().count() > 1000);
        collect(&source, &mut network, &mut popups);
        cosmetic_site_exceptions(&source, &mut leave_style);
        if path.ends_with("/easylist.txt") {
            let rules = crate::cosmetic_filter::compile(&source);
            assert!(!rules.is_empty(), "empty built-in cosmetic subset");
            fs::write(out.join("cosmetic.tsv"), rules).expect("write cosmetic subset");
        }
    }
    for (name, rules) in [
        ("network.dat", network),
        ("popup.dat", popups),
        ("no-cosmetic.dat", leave_style),
    ] {
        assert!(!rules.is_empty());
        fs::write(out.join(name), engine(rules).serialize()).expect("write bundled filter table");
    }
}
