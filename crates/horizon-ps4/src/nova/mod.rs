//! Horizon Nova's offline foundation (NOTICE.md: offline profiles instead of Microsoft
//! sign-in). A profile is a player on this console: a name they choose, a UUID that stays
//! theirs across renames, their own settings folder and their own skin and cape files.
//! One profile belongs to each PS4 user; split-screen guests get folders of their own
//! when they join.
//!
//! - [`name`] validates and suggests player names, as the game itself does.
//! - [`profile`] keeps the profiles under `/data/horizon/profiles`, each written whole
//!   or not at all.
//! - [`launch`] builds the game's arguments and environment for a profile.
//! - [`settings`] takes the base port's server list and options for a profile's first launch.
//! - [`flow`] runs the first start and the account page without Microsoft's network.

pub mod flow;
pub mod launch;
pub mod name;
pub mod profile;
pub mod settings;
