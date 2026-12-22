//! Where the desktop game keeps the player's files (saves, settings, the log, crash reports): the folder
//! the system has for that, because the game's own folder may be read-only or be replaced by a new version.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// `%APPDATA%\Autonation` on Windows, `~/.local/share/autonation` (or `$XDG_DATA_HOME`) elsewhere, or
/// the folder the game was started from if the system names none.
pub fn folder() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let folder = if cfg!(windows) {
            var("APPDATA").map(|p| p.join("Autonation"))
        } else {
            var("XDG_DATA_HOME").or_else(|| var("HOME").map(|p| p.join(".local/share"))).map(|p| p.join("autonation"))
        };
        // what a soak test does to its saves and settings is not the player's business
        let folder = if crate::lookup("soak").is_some() { folder.map(|f| f.join("soak")) } else { folder };
        folder.filter(|f| std::fs::create_dir_all(f).is_ok()).unwrap_or_else(|| PathBuf::from("."))
    })
}

/// Are the pictures of the models packed for the graphics card (`crates/pack`)? In the download they are.
pub fn pictures_are_packed() -> bool {
    static PACKED: OnceLock<bool> = OnceLock::new();
    *PACKED.get_or_init(|| {
        let root = bevy::asset::io::file::FileAssetReader::new("assets").root_path().join("models/textures");
        root.join("white_color.ktx2").exists()
    })
}

/// Writes a file whole or not at all: if the game stops halfway, the old one is still there.
pub fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    let mut half = path.as_os_str().to_owned();
    half.push(".part");
    std::fs::write(&half, text)?;
    std::fs::rename(&half, path)
}

#[test]
fn a_file_is_replaced_whole() {
    let path = std::env::temp_dir().join(format!("autonation-files-{}.json", std::process::id()));
    write_whole(&path, "first").unwrap();
    write_whole(&path, "second").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
    std::fs::remove_file(path).unwrap();
}
