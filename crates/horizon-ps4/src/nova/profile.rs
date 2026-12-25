//! The console's players: a profile kept for each PS4 user (the one the smoke test's user
//! service reads) and, later, for each split-screen guest seat. A profile is a name the
//! player chose and a UUID derived from it the way vanilla derives an offline player's
//! (`UUID.nameUUIDFromBytes("OfflinePlayer:" + name)`), which **stays** when the name is
//! changed: the player's worlds and inventory follow the UUID, not the letters.
//!
//! Everything lives under `<base>/profiles`, one folder per player:
//!
//! ```text
//! /data/horizon/profiles/user-440218517/profile.json   this PS4 user's player
//! /data/horizon/profiles/guest-2/profile.json          the second pad, when it joins
//! ```
//!
//! The same folder is the game's `--player-dir` (the engine's per-player settings), and
//! holds the player's own `skin.png` and `cape.png`. Files are written whole or not at all.

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// MD5 (RFC 1321). Only names' offline UUIDs are hashed with it, as vanilla's
/// `UUID.nameUUIDFromBytes` does; nothing here relies on MD5 for security.
fn md5(input: &[u8]) -> [u8; 16] {
    /// `floor(abs(sin(i)) * 2^32)` for `i` in 1..=64.
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    /// The shifts, round by round.
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, //
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, //
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, //
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let mut a: u32 = 0x6745_2301;
    let mut b: u32 = 0xefcd_ab89;
    let mut c: u32 = 0x98ba_dcfe;
    let mut d: u32 = 0x1032_5476;
    let mut message = input.to_vec();
    let bits = u64::try_from(input.len())
        .unwrap_or(u64::MAX)
        .wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bits.to_le_bytes());
    for chunk in message.chunks(64) {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            *word = u32::from_le_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        let (mut a0, mut b0, mut c0, mut d0) = (a, b, c, d);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b0 & c0) | (!b0 & d0), i),
                1 => ((d0 & b0) | (!d0 & c0), (5 * i + 1) % 16),
                2 => (b0 ^ c0 ^ d0, (3 * i + 5) % 16),
                _ => (c0 ^ (b0 | !d0), (7 * i) % 16),
            };
            let sum = f
                .wrapping_add(a0)
                .wrapping_add(K[i])
                .wrapping_add(m[g])
                .rotate_left(S[i]);
            a0 = d0;
            d0 = c0;
            c0 = b0;
            b0 = b0.wrapping_add(sum);
        }
        a = a.wrapping_add(a0);
        b = b.wrapping_add(b0);
        c = c.wrapping_add(c0);
        d = d.wrapping_add(d0);
    }
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a.to_le_bytes());
    out[4..8].copy_from_slice(&b.to_le_bytes());
    out[8..12].copy_from_slice(&c.to_le_bytes());
    out[12..16].copy_from_slice(&d.to_le_bytes());
    out
}

/// `UUID.nameUUIDFromBytes("OfflinePlayer:" + name)`: MD5, version 3, IETF variant. A
/// server in offline mode makes the player's UUID from the name this same way, so two
/// profiles with one name between them (letters in another case included, see [`super::name`])
/// would step on each other; the UUID kept in the profile is this one, and it does not
/// change with the name.
pub fn offline_uuid(name: &str) -> u128 {
    let mut h = md5(format!("OfflinePlayer:{name}").as_bytes());
    h[6] = (h[6] & 0x0f) | 0x30;
    h[8] = (h[8] & 0x3f) | 0x80;
    u128::from_be_bytes(h)
}

/// A UUID as vanilla prints it: 8-4-4-4-12, lowercase.
pub fn uuid_string(uuid: u128) -> String {
    let hex = format!("{uuid:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// The split-screen seats that get guest profiles, when they join: the pads after the
/// first, which is the PS4 user's own.
pub const GUEST_SEATS: [u8; 3] = [2, 3, 4];

/// Whose profile a folder holds. The PS4's own user service gives the number of each
/// signed-in user; a guest seat is the pad it plays on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A signed-in PS4 user (their `sceUserServiceGetInitialUser` id).
    User(i32),
    /// A split-screen seat: the second, third or fourth pad.
    Guest(u8),
}

impl Kind {
    /// The folder under `profiles` that is this player's own.
    pub fn folder(self) -> String {
        match self {
            Self::User(id) => format!("user-{id}"),
            Self::Guest(seat) => format!("guest-{seat}"),
        }
    }
}

/// A skin's arms, as the game's skin files come: `classic` (4 pixels) or `slim` (3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SkinModel {
    #[default]
    Classic,
    Slim,
}

impl SkinModel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Slim => "slim",
        }
    }

    fn from_text(text: &str) -> Self {
        match text {
            "slim" => Self::Slim,
            _ => Self::Classic,
        }
    }
}

/// A player on this console.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    /// The name they play under; [`super::name::validate`] accepts it.
    pub name: String,
    /// This player's UUID (dashed), stable when the name changes: worlds and inventory
    /// follow it, on this console and on every server that knows them by it.
    pub uuid: String,
    /// When the profile was made (`SystemTime`, seconds).
    pub created_at: u64,
    /// This player's own skin in their folder, if they put one there (`skin.png`).
    pub skin: Option<String>,
    /// This player's own cape in their folder, if they put one there (`cape.png`).
    pub cape: Option<String>,
    /// The arms of [`Self::skin`].
    pub model: SkinModel,
}

impl Profile {
    /// A new player: the UUID their name gives them, the way vanilla gives an offline
    /// player theirs.
    pub fn new(name: String) -> Self {
        Self {
            uuid: uuid_string(offline_uuid(&name)),
            name,
            created_at: now(),
            skin: None,
            cape: None,
            model: SkinModel::Classic,
        }
    }

    /// The player under a new name, keeping the UUID: their progress follows it.
    pub fn renamed(&self, name: String) -> Self {
        Self {
            name,
            ..self.clone()
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "nova": 1,
            "name": self.name,
            "uuid": self.uuid,
            "created_at": self.created_at,
            "skin": self.skin,
            "cape": self.cape,
            "model": self.model.as_str(),
        })
    }

    fn from_json(v: &Value) -> Option<Self> {
        Some(Self {
            name: v["name"].as_str()?.to_owned(),
            uuid: v["uuid"].as_str()?.to_owned(),
            created_at: v["created_at"].as_u64().unwrap_or(0),
            skin: v["skin"].as_str().map(str::to_owned),
            cape: v["cape"].as_str().map(str::to_owned),
            model: v["model"]
                .as_str()
                .map_or(SkinModel::Classic, SkinModel::from_text),
        })
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// All the profiles on this console, one folder per player. Nothing is read before it is
/// asked for; every write leaves a whole file or the one that was there.
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// The profiles under `<base>/profiles`.
    pub fn new(base: &Path) -> Self {
        Self {
            root: base.join("profiles"),
        }
    }

    /// The folder of one player's own files: their profile, settings, skin and cape.
    pub fn folder(&self, kind: Kind) -> PathBuf {
        self.root.join(kind.folder())
    }

    /// The player's profile, if they have one and it is intact.
    pub fn load(&self, kind: Kind) -> Option<Profile> {
        let bytes = fs::read(self.folder(kind).join("profile.json")).ok()?;
        let v: Value = serde_json::from_slice(&bytes).ok()?;
        Profile::from_json(&v)
    }

    /// Keeps the player's profile, whole or not at all, readable by this user only.
    /// The name is checked again here, so a hand-edited file cannot make a broken one.
    pub fn save(&self, kind: Kind, profile: &Profile) -> Result<(), String> {
        if super::name::validate(&profile.name).is_err() {
            return Err(format!("not a player name: {}", profile.name));
        }
        let folder = self.folder(kind);
        fs::create_dir_all(&folder)
            .map_err(|e| format!("could not make {}: {e}", folder.display()))?;
        write_private(&folder.join("profile.json"), &profile.to_json())
    }

    /// Every profile on this console with its kind; a damaged folder is skipped, not a
    /// wall for the others.
    pub fn players(&self) -> Vec<(Kind, String)> {
        let mut found = Vec::new();
        let Ok(entries) = fs::read_dir(&self.root) else {
            return found;
        };
        for entry in entries.flatten() {
            let Some(kind) = parse_folder(&entry.file_name().to_string_lossy()) else {
                continue;
            };
            if let Some(profile) = self.load(kind) {
                found.push((kind, profile.name));
            }
        }
        found.sort_by_key(|(kind, _)| kind.folder());
        found
    }
}

/// `user-<id>` and `guest-<seat>`, back to the kind they name.
fn parse_folder(name: &str) -> Option<Kind> {
    let (user, guest) = (name.strip_prefix("user-"), name.strip_prefix("guest-"));
    if let Some(id) = user {
        return Some(Kind::User(id.parse().ok()?));
    }
    let seat = guest?.parse::<u8>().ok()?;
    GUEST_SEATS.contains(&seat).then_some(Kind::Guest(seat))
}

/// Writes whole or not at all, readable by this user only: the same shape the sign-in's
/// own files use (`setup::msa::write_private`).
fn write_private(path: &Path, value: &Value) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("could not save {}: {e}", path.display());
    let new = path.with_extension("new");
    let _ = fs::remove_file(&new);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&new).map_err(failed)?;
    file.write_all(value.to_string().as_bytes())
        .map_err(failed)?;
    file.sync_all().map_err(failed)?;
    fs::rename(&new, path).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::mock::folder;

    #[test]
    fn md5_matches_rfc_1321() {
        let hex = |d: [u8; 16]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex(md5(b"The quick brown fox jumps over the lazy dog")),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
    }

    #[test]
    fn the_offline_uuid_is_vanillas() {
        // UUID.nameUUIDFromBytes("OfflinePlayer:Notch"), as horizon-protocol's own test has it.
        assert_eq!(
            uuid_string(offline_uuid("Notch")),
            "b50ad385-829d-3141-a216-7e7d7539ba7f"
        );
        // Version 3 (byte 6's high nibble) and the IETF variant (byte 8's top bits).
        let uuid = offline_uuid("Nova");
        assert_eq!((uuid >> 72) as u8 >> 4, 3);
        assert_eq!((uuid >> 56) as u8 >> 6, 2, "byte 8 sits at bits 56..63");
        assert_eq!(offline_uuid("Nova"), offline_uuid("Nova"), "stable");
        assert_ne!(offline_uuid("Nova"), offline_uuid("Nova2"));
    }

    #[test]
    fn a_profile_is_kept_whole_and_privately() {
        let base = folder("nova-profile");
        let store = Store::new(&base);
        let kind = Kind::User(440_218_517);
        let profile = Profile::new("Steve".into());
        assert!(store.load(kind).is_none(), "nothing before the first save");
        store.save(kind, &profile).unwrap();

        assert_eq!(store.load(kind).as_ref(), Some(&profile));
        assert_eq!(store.players(), vec![(kind, "Steve".into())]);
        let path = store.folder(kind).join("profile.json");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        assert!(
            !path.with_extension("new").exists(),
            "no half file is left behind"
        );
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn renaming_keeps_the_identity() {
        let base = folder("nova-rename");
        let store = Store::new(&base);
        let kind = Kind::User(1);
        let first = Profile::new("Steve".into());
        store.save(kind, &first).unwrap();
        let renamed = first.renamed("StevePlays".into());
        store.save(kind, &renamed).unwrap();
        let kept = store.load(kind).unwrap();
        assert_eq!(
            kept.uuid, first.uuid,
            "the UUID, and so the progress, stays"
        );
        assert_eq!(kept.name, "StevePlays");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn one_player_comes_back_as_themselves_and_a_guest_has_their_own_folder() {
        let base = folder("nova-two");
        let store = Store::new(&base);
        let (user, guest) = (Kind::User(1), Kind::Guest(2));
        let steve = Profile::new("Steve".into());
        let alex = Profile::new("Alex".into());
        store.save(user, &steve).unwrap();
        store.save(guest, &alex).unwrap();
        assert_eq!(store.load(user).as_ref(), Some(&steve));
        assert_eq!(store.load(guest).as_ref(), Some(&alex));
        let names = store.players();
        assert_eq!(names.len(), 2, "a guest seat is a player of their own");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_damaged_or_wrong_file_is_neither_a_wall_nor_saved() {
        let base = folder("nova-damaged");
        let store = Store::new(&base);
        let kind = Kind::User(7);
        let folder = store.folder(kind);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("profile.json"), "{").unwrap();
        assert!(store.load(kind).is_none(), "damaged: none, not a panic");
        assert_eq!(store.players(), Vec::<(Kind, String)>::new());
        assert!(store.save(kind, &Profile::new("bad name".into())).is_err());
        assert!(parse_folder("guest-5").is_none(), "the fourth seat only");
        assert_eq!(parse_folder("user-42"), Some(Kind::User(42)));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_second_save_replaces_the_first_whole() {
        let base = folder("nova-again");
        let store = Store::new(&base);
        let kind = Kind::Guest(3);
        store.save(kind, &Profile::new("Nova".into())).unwrap();
        store.save(kind, &Profile::new("Nova2".into())).unwrap();
        assert_eq!(store.load(kind).unwrap().name, "Nova2");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn skins_and_models_round_trip() {
        let base = folder("nova-skin");
        let store = Store::new(&base);
        let mut dressed = Profile::new("Steve".into());
        dressed.skin = Some("skin.png".into());
        dressed.cape = Some("cape.png".into());
        dressed.model = SkinModel::Slim;
        store.save(Kind::User(1), &dressed).unwrap();
        assert_eq!(store.load(Kind::User(1)).as_ref(), Some(&dressed));
        assert_eq!(dressed.model.as_str(), "slim");
        std::fs::remove_dir_all(base).unwrap();
    }
}
