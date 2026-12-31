//! Checks the catalogs of the words of the pages (`locales/*.json`), and embeds them.

fn main() {
    // The words of the gallery, one JSON file for each language: a key a language lacks, a name in
    // a `{..}` that is not the same, or a key nothing says stops the build.
    weft_catalog::build::check("locales", &["src"]);
    println!("cargo:rerun-if-changed=build.rs");
}
