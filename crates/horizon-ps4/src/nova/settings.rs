//! The files a player of the base port keeps (NOTICE.md: per-profile folders). Before Nova
//! gave every profile a folder of its own (`--player-dir`), `servers.dat` and `options.txt`
//! sat in the game folder for the console's one player. The first launch of a profile that
//! has neither takes the old ones from there, so a player who comes over from the base port
//! keeps their server list and their settings.

use std::fs;
use std::io::Write;
use std::path::Path;

/// The files the base port kept in the game folder for its one player, which the game now
/// reads from the profile's own folder: their server list and their options.
pub const PER_PLAYER: &[&str] = &["servers.dat", "options.txt"];

/// Takes each of [`PER_PLAYER`] from `base` for `dir` when the player does not have one of
/// their own yet and the base port still holds it: the file is copied whole (a new file
/// first, then renamed), readable by this user only, like every save of Nova's. A file of
/// the player's own always wins, and the base port's copies are left untouched, so each
/// later profile can take them too. How many files were taken.
pub fn migrate(base: &Path, dir: &Path) -> usize {
    let mut taken = 0;
    for &name in PER_PLAYER {
        let (old, own) = (base.join(name), dir.join(name));
        if own.is_file() || !old.is_file() {
            continue;
        }
        let Ok(bytes) = fs::read(&old) else {
            continue;
        };
        if write_whole(&own, &bytes).is_ok() {
            taken += 1;
        }
    }
    taken
}

/// Writes `bytes` to `path` whole or not at all, readable by this user only: the same shape
/// `profile::write_private` gives `profile.json`. `path`'s folder is made when missing.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), std::io::Error> {
    let new = path.with_file_name(format!(
        "{}.new",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    let _ = fs::remove_file(&new);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&new, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::mock::folder;

    /// A player of the base port finds their list and settings in their own folder on the
    /// first launch, and only then: a second launch changes nothing.
    #[test]
    fn a_base_port_player_keeps_their_list_and_settings() {
        let base = folder("nova-settings-legacy");
        fs::write(base.join("servers.dat"), b"a list").unwrap();
        fs::write(base.join("options.txt"), b"options").unwrap();
        let dir = base.join("profiles/user-1");
        assert_eq!(migrate(&base, &dir), 2, "both files, first launch");
        assert_eq!(fs::read(dir.join("servers.dat")).unwrap(), b"a list");
        assert_eq!(fs::read(dir.join("options.txt")).unwrap(), b"options");
        assert_eq!(migrate(&base, &dir), 0, "taken already");
        // The base port's copies stay: a second profile can take them too.
        assert!(base.join("servers.dat").is_file());
        let guest = base.join("profiles/guest-2");
        assert_eq!(migrate(&base, &guest), 2);
        fs::remove_dir_all(base).unwrap();
    }

    /// What the player already has wins: the base port's file never overwrites their own.
    #[test]
    fn the_players_own_files_win() {
        let base = folder("nova-settings-own");
        fs::write(base.join("servers.dat"), b"old").unwrap();
        let dir = base.join("profiles/user-1");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("servers.dat"), b"mine").unwrap();
        assert_eq!(migrate(&base, &dir), 0);
        assert_eq!(fs::read(dir.join("servers.dat")).unwrap(), b"mine");
        fs::remove_dir_all(base).unwrap();
    }

    /// A console the base port never ran on: nothing to take, and no folder is made.
    #[test]
    fn a_new_console_takes_nothing_and_makes_no_folder() {
        let base = folder("nova-settings-new");
        let dir = base.join("profiles/user-1");
        assert_eq!(migrate(&base, &dir), 0);
        assert!(!dir.is_dir());
        fs::remove_dir_all(base).unwrap();
    }
}
