//! Player names for profiles: the game's own rules (3 to 16 letters, digits or underscores),
//! a suggestion for a first player, and which other player here already has a name.

use super::profile::{Kind, Store};

/// The most characters a name takes, as the login packet does (`StrN<16>`).
pub const MAX: usize = 16;

/// Why a name cannot be a player's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad {
    /// Fewer than the three characters every server takes.
    TooShort,
    /// More than [`MAX`]; the login packet would cut it.
    TooLong,
    /// A character outside letters, digits and underscores.
    Character(char),
}

impl std::fmt::Display for Bad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort => write!(f, "A name takes at least 3 characters."),
            Self::TooLong => write!(f, "A name takes at most {MAX} characters."),
            Self::Character(c) => {
                write!(
                    f,
                    "Only letters, digits and underscores are allowed, not '{c}'."
                )
            }
        }
    }
}

/// Whether a name is one a server takes (`split_profiles::valid_name`'s rule: 3 to 16
/// letters, digits or underscores), and the reason when it is not.
pub fn validate(name: &str) -> Result<(), Bad> {
    if name.len() < 3 {
        return Err(Bad::TooShort);
    }
    if name.len() > MAX {
        return Err(Bad::TooLong);
    }
    if let Some(c) = name
        .chars()
        .find(|c| !c.is_ascii_alphanumeric() && *c != '_')
    {
        return Err(Bad::Character(c));
    }
    Ok(())
}

/// The letters, digits and underscores of `text`, in order, up to [`MAX`]. A typed
/// name comes from the console's keyboard, and only its usable part is kept.
pub fn sanitise(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(MAX)
        .collect()
}

/// A name for a first player: this fork's own, with a number when another player here
/// already has it (the second player is 2, the way pads and players are counted).
/// `taken` is asked for every candidate, so a live list stays fresh.
pub fn suggest(taken: impl Fn(&str) -> bool) -> String {
    let mut n = 0;
    loop {
        let candidate = if n == 0 {
            "Nova".into()
        } else {
            format!("Nova{}", n + 1)
        };
        if !taken(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// Whether `a` and `b` are the same name to a server that ignores case: the same letters
/// in another case are the same player, and would kick each other off an offline server.
pub fn same_ignoring_case(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The other profile on this console that already has `name`, if any, ignoring case.
/// A profile's own kind never counts: renaming themselves `Steve` to `STEVE` is theirs.
pub fn taken_by(store: &Store, kind: Kind, name: &str) -> Option<Kind> {
    store
        .players()
        .into_iter()
        .find(|(other, other_name)| *other != kind && same_ignoring_case(other_name, name))
        .map(|(other, _)| other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::mock::folder;
    use std::path::Path;

    #[test]
    fn the_games_own_rules_decide() {
        assert_eq!(validate("Steve"), Ok(()));
        assert_eq!(validate("N0va_4"), Ok(()));
        assert_eq!(validate("ab"), Err(Bad::TooShort));
        assert_eq!(validate(""), Err(Bad::TooShort));
        assert_eq!(validate(&"a".repeat(MAX + 1)), Err(Bad::TooLong));
        assert_eq!(validate("has space"), Err(Bad::Character(' ')));
        assert_eq!(validate("été"), Err(Bad::Character('é')));
    }

    #[test]
    fn a_suggested_name_is_valid_and_fresh() {
        let mut taken: Vec<&str> = Vec::new();
        let first = suggest(|n| taken.contains(&n));
        assert!(first == "Nova" && validate(&first).is_ok());
        taken.push("Nova");
        let second = suggest(|n| taken.contains(&n));
        assert_eq!(second, "Nova2", "the numbers follow the players here");
        taken.push("Nova2");
        let third = suggest(|n| taken.contains(&n));
        assert_eq!(third, "Nova3");
        assert!(validate(&third).is_ok());
    }

    #[test]
    fn sanitise_keeps_the_usable_part_of_anything() {
        assert_eq!(sanitise("  Steve "), "Steve");
        assert_eq!(
            sanitise("Mo'Rón!"),
            "MoRn",
            "the letters that are left, as they are"
        );
        assert_eq!(sanitise(&"x".repeat(99)), "x".repeat(MAX));
        assert_eq!(sanitise("---"), "");
    }

    #[test]
    fn another_player_with_the_same_letters_in_another_case_is_found() {
        assert!(same_ignoring_case("Steve", "steve"));
        assert!(!same_ignoring_case("Steve", "Steve2"));
        assert!(!same_ignoring_case("Steve", ""));
    }

    #[test]
    fn taken_by_finds_another_console_player_ignoring_case() {
        let base = folder("nova-taken");
        let store = Store::new(Path::new(&base));
        let steve = super::super::profile::Profile::new("Steve".into());
        store.save(Kind::User(1), &steve).unwrap();
        assert_eq!(
            taken_by(&store, Kind::User(2), "steve"),
            Some(Kind::User(1))
        );
        assert_eq!(
            taken_by(&store, Kind::Guest(2), "STEVE"),
            Some(Kind::User(1))
        );
        assert_eq!(
            taken_by(&store, Kind::User(1), "STEVE"),
            None,
            "their own name is theirs"
        );
        assert_eq!(taken_by(&store, Kind::User(2), "Alex"), None);
        std::fs::remove_dir_all(base).unwrap();
    }
}
