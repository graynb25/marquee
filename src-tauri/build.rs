use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is missing"));
    let version_path = manifest_dir.join("..").join("VERSION");
    let version = fs::read_to_string(&version_path)
        .expect("VERSION file is missing at the repository root")
        .trim()
        .to_string();
    let cargo_version = env::var("CARGO_PKG_VERSION").unwrap_or_default();

    if !version.is_empty() && version != cargo_version {
        panic!(
            "VERSION {version} does not match Cargo.toml {cargo_version}. Run pnpm version:sync."
        );
    }

    tauri_build::build();
}
