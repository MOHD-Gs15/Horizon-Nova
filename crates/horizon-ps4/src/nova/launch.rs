//! What the game starts with on this console for one profile: the arguments (its folders,
//! the player's own folder, their name) and the environment (their skin and cape files).
//! Mirrors the base port's `launch_args`; nothing here asks the network anything.

use super::profile::Profile;
use std::ffi::{OsStr, OsString};
use std::path::Path;

/// The game's start for one profile: its arguments, and the environment the profile
/// adds (set before the game runs, by [`apply`]).
pub struct Launch {
    pub args: Vec<OsString>,
    /// The profile's files as the engine reads them (`HORIZON_OFFLINE_SKIN` and friends).
    pub env: Vec<(&'static str, OsString)>,
}

/// The arguments and environment `profile` starts the game with, from the folders this
/// console runs on. Adds to the base port's `launch_args`:
///
/// - `--player-dir`: the profile's own folder, so their `options.txt`, `servers.dat`,
///   `horizon-player.txt`, logs and screenshots stay theirs; the game folder keeps what
///   players share (worlds, packs, mods).
/// - `--name`: the profile's name, which an offline-mode server knows them by (its UUID
///   is derived from it there, exactly as this profile derived its own at creation).
pub fn build(
    profile: &Profile,
    base: &Path,
    resources: &Path,
    dir: &Path,
    first_settings: bool,
) -> Launch {
    let mut args: Vec<OsString> = Vec::new();
    if first_settings {
        // The PS4's Jaguar cores keep up with this one until the player has settings.
        args.push("--render-distance".into());
        args.push("6".into());
    }
    let folder = |value: &Path| value.as_os_str().to_os_string();
    for (flag, value) in [
        ("--resources", folder(resources)),
        ("--game-dir", folder(base)),
        ("--home", folder(base)),
        ("--player-dir", folder(dir)),
        ("--name", profile.name.as_str().into()),
        ("--width", "1920".into()),
        ("--height", "1080".into()),
    ] {
        args.push(OsStr::new(flag).to_owned());
        args.push(value);
    }
    args.push("--fullscreen".into());
    let mut env = Vec::new();
    let own = |name: &str| dir.join(name).into_os_string();
    if let Some(skin) = &profile.skin {
        env.push(("HORIZON_OFFLINE_SKIN", own(skin)));
        env.push(("HORIZON_OFFLINE_SKIN_MODEL", profile.model.as_str().into()));
    }
    if let Some(cape) = &profile.cape {
        env.push(("HORIZON_OFFLINE_CAPE", own(cape)));
    }
    Launch { args, env }
}

/// Whether the player has settings of their own yet. `options.txt` lives in the
/// player's folder with `--player-dir`; a game folder the base port ran still counts,
/// so a player who comes over from it keeps their window as it was.
pub fn first_settings(base: &Path, dir: &Path) -> bool {
    !dir.join("options.txt").is_file() && !base.join("options.txt").is_file()
}

/// Sets the profile's environment. The launcher's one thread runs this before the game
/// starts its own; Rust holds `set_var` unsafe for threaded callers, and this is the
/// same hand-off the game's `--session-file` already runs through.
pub fn apply(launch: &Launch) {
    for (key, value) in &launch.env {
        // SAFETY: the launcher phase has no reader threads; the game's own threads
        // start after this, from the same thread that built the arguments.
        unsafe { std::env::set_var(key, value) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn words(launch: &Launch) -> Vec<String> {
        launch
            .args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn the_game_knows_whose_folder_and_name_it_runs_in() {
        let profile = Profile::new("Steve".into());
        let (base, resources, dir) = (
            PathBuf::from("/data/horizon"),
            PathBuf::from("/r"),
            PathBuf::from("/p"),
        );
        let launch = build(&profile, &base, &resources, &dir, false);
        let args = words(&launch);
        let pair = |flag: &str| {
            args.iter()
                .position(|a| a == flag)
                .and_then(|at| args.get(at + 1))
                .cloned()
                .unwrap_or_default()
        };
        assert_eq!(pair("--name"), "Steve");
        assert_eq!(pair("--player-dir"), "/p");
        assert_eq!(pair("--game-dir"), "/data/horizon");
        assert_eq!(pair("--home"), "/data/horizon");
        assert_eq!(pair("--resources"), "/r");
        assert_eq!(pair("--width"), "1920");
        assert_eq!(pair("--height"), "1080");
        assert_eq!(args.last().unwrap(), "--fullscreen");
        assert!(
            !args.contains(&"--render-distance".to_string()),
            "not until they have settings"
        );
        assert!(
            !args.contains(&"--session-file".to_string()),
            "no Microsoft session to give"
        );
    }

    #[test]
    fn a_first_player_gets_the_distance_the_ps4_keeps_up_with() {
        let profile = Profile::new("Nova".into());
        let base = crate::setup::mock::folder("nova-launch-settings");
        let launch = build(&profile, &base, Path::new("/r"), &base, true);
        let args = words(&launch);
        assert_eq!(args[0], "--render-distance");
        assert_eq!(args[1], "6");
        assert!(first_settings(Path::new("/nowhere"), Path::new("/nowhere")));
        std::fs::write(base.join("options.txt"), "").unwrap();
        assert!(
            !first_settings(&base, &base),
            "settings of their own end the default"
        );
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn skins_and_capes_arrive_as_the_engines_own_offline_files() {
        let mut dressed = Profile::new("Steve".into());
        dressed.skin = Some("skin.png".into());
        dressed.cape = Some("cape.png".into());
        dressed.model = super::super::profile::SkinModel::Slim;
        let dir = PathBuf::from("/data/horizon/profiles/user-1");
        let launch = build(&dressed, Path::new("/b"), Path::new("/r"), &dir, false);
        let env: std::collections::HashMap<_, _> = launch
            .env
            .iter()
            .map(|(k, v)| (*k, v.to_string_lossy().into_owned()))
            .collect();
        assert_eq!(
            env["HORIZON_OFFLINE_SKIN"],
            "/data/horizon/profiles/user-1/skin.png"
        );
        assert_eq!(env["HORIZON_OFFLINE_SKIN_MODEL"], "slim");
        assert_eq!(
            env["HORIZON_OFFLINE_CAPE"],
            "/data/horizon/profiles/user-1/cape.png"
        );
        // An undressed player sets none: the engine's own default skin shows.
        let plain = build(
            &Profile::new("Nova".into()),
            Path::new("/b"),
            Path::new("/r"),
            &dir,
            false,
        );
        assert!(plain.env.is_empty());
    }

    #[test]
    fn apply_puts_the_files_where_the_engine_reads_them() {
        let mut dressed = Profile::new("Steve".into());
        dressed.skin = Some("skin.png".into());
        let launch = build(
            &dressed,
            Path::new("/b"),
            Path::new("/r"),
            Path::new("/p"),
            false,
        );
        apply(&launch);
        assert_eq!(
            std::env::var("HORIZON_OFFLINE_SKIN").unwrap(),
            "/p/skin.png"
        );
        assert_eq!(
            std::env::var("HORIZON_OFFLINE_SKIN_MODEL").unwrap(),
            "classic"
        );
    }
}
