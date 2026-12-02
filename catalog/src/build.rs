//! The check for a `build.rs`.

use std::path::PathBuf;

use crate::Check;

/// Checks the catalogs in `dir` against the source in `sources` (both relative to the package),
/// and has cargo run the build script again when either changes. A catalog that does not match
/// fails the build, with a line for each key; one that does is written, with every other, to
/// `weft_catalogs.rs` in `OUT_DIR`, which `weft::include_catalogs!()` includes.
///
/// ```no_run
/// // build.rs
/// fn main() {
///     weft_catalog::build::check("locales", &["src"]);
/// }
/// ```
pub fn check(dir: &str, sources: &[&str]) {
    check_with(dir, sources, |c| c);
}

/// As `check`, with the options of the check set by `options` (the first language, a prefix of
/// keys to keep).
///
/// ```no_run
/// // build.rs
/// fn main() {
///     weft_catalog::build::check_with("locales", &["src"], |c| c.base_language("vi").keep("day."));
/// }
/// ```
pub fn check_with(dir: &str, sources: &[&str], options: impl FnOnce(Check) -> Check) {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| ".".into()));
    println!("cargo:rerun-if-changed={dir}");
    let mut check = options(Check::new(root.join(dir)));
    for s in sources {
        println!("cargo:rerun-if-changed={s}");
        check = check.source(root.join(s));
    }
    match check.run() {
        Ok(checked) => {
            let mut out = String::from(
                "/// The catalogs that were checked: a language and its JSON.\npub static CATALOGS: &[(&str, &str)] = &[\n",
            );
            for (c, path) in checked.catalogs.iter().zip(&checked.files) {
                out.push_str(&format!(
                    "    ({:?}, include_str!({:?})),\n",
                    c.language,
                    path.display().to_string()
                ));
            }
            out.push_str("];\n");
            if let Some(dir) = std::env::var_os("OUT_DIR") {
                std::fs::write(PathBuf::from(dir).join("weft_catalogs.rs"), out)
                    .expect("the catalogs are written to OUT_DIR");
            }
        }
        Err(report) => {
            // Paths are written as the package has them, not as this machine does.
            let root = root.display().to_string().replace('\\', "/");
            for problem in &report.problems {
                eprintln!(
                    "error: {}",
                    problem.to_string().replace(&format!("{root}/"), "")
                );
            }
            eprintln!(
                "error: the catalogs do not match ({} problems)",
                report.problems.len()
            );
            std::process::exit(1);
        }
    }
}
