//! The first start without Microsoft's network (NOTICE.md): the PS4 user's profile —
//! their name, the first time — the game files from their own copy of Minecraft
//! (imported over USB or GoldHEN's FTP, or downloaded from Mojang's public servers when
//! this build is told it may), and the home screen, whose Account page becomes the
//! profile's own.

use super::name;
use super::profile::{Kind, Profile, Store};
use crate::setup::Step;
use crate::setup::first_start::{Install, Key, Ui, describe, in_background};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// Whether this start runs Nova's offline flow: every start does, unless
/// `HORIZON_NOVA_MSA=1` asks for the base port's Microsoft sign-in instead (debugging,
/// or a player who wants their own account's online servers and accepts what that asks).
pub fn enabled() -> bool {
    std::env::var("HORIZON_NOVA_MSA").as_deref() != Ok("1")
}

/// Whether the game files may be fetched from Mojang's public servers, which the base
/// port's own installer downloads from without any account. The files page offers
/// the download to everyone, and choosing it there is the opt-in NOTICE.md asks
/// for, made by a player who knows they own the game; `HORIZON_NOVA_DOWNLOAD=1`
/// makes Download the page's first choice instead of the check.
pub fn download_allowed() -> bool {
    std::env::var("HORIZON_NOVA_DOWNLOAD").as_deref() == Ok("1")
}

/// The text entry the console's keyboard gives the launcher: the system's IME dialog
/// over the pad, on the screen the first start shows its pages on. `None`: the player
/// went back.
pub trait NameEntry {
    fn ask(&self, initial: &str) -> Option<String>;
}

/// The files-page menu row's marker: the chosen one is the one pointed at.
fn row(choice: usize, at: usize, label: &str) -> String {
    if choice == at {
        format!(">  {label}")
    } else {
        format!("   {label}")
    }
}

/// What the flows run on: the folders, the PS4 user whose profile it is, whether the
/// game files are in place, and the base port's own installer and the USB copy for
/// when they are not yet.
pub struct Ctx<'a> {
    /// `/data/horizon` on the console (`crate::data_dir`).
    pub base: &'a Path,
    /// The PS4 user the profile belongs to (`sceUserServiceGetInitialUser`'s number).
    pub user: i32,
    /// Whether the game's files are in place, the way the base port's setup means it
    /// (`resources/26.3/horizon-resources.json`).
    pub prepared: &'a (dyn Fn() -> bool + Sync),
    /// The base port's own installer (`crate::setup::install`).
    pub install: Install<'a>,
    /// The USB copy (`crate::setup::copy_prepared` on the drive's prepared folder).
    pub copy: Install<'a>,
    /// Whether [`download_allowed`] said so: Download is then the files page's first
    /// choice.
    pub download_allowed: bool,
}

/// The player closed the launcher.
#[derive(Debug, PartialEq, Eq)]
pub struct GaveUp;

fn ask_key(ui: &dyn Ui) -> Key {
    loop {
        if let Some(key @ (Key::Confirm | Key::Back)) = ui.key() {
            return key;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The sentence that says no to a name, or none when it will do: the game's own rules,
/// and another player here who already has it, in any case.
fn name_check(store: &Store, kind: Kind, typed: &str) -> Result<(), String> {
    if let Err(bad) = name::validate(typed) {
        return Err(bad.to_string());
    }
    if name::taken_by(store, kind, typed).is_some() {
        return Err(format!("{typed} is another player's name on this console."));
    }
    Ok(())
}

/// A name the player types and accepts, starting from `start`. `check` gives the
/// sentence that says no; `Err`: the player kept `start` (or closed the page).
fn choose(
    ui: &dyn Ui,
    names: &dyn NameEntry,
    check: impl Fn(&str) -> Result<(), String>,
    title: &str,
    intro: &[&str],
    start: &str,
) -> Result<String, ()> {
    loop {
        {
            let mut lines: Vec<String> = intro.iter().map(|s| (*s).to_string()).collect();
            lines.push(String::new());
            lines.push("Cross: choose a name".into());
            lines.push(format!("Circle: keep {start}"));
            ui.page(title, &lines.iter().map(String::as_str).collect::<Vec<_>>());
        }
        match ask_key(ui) {
            Key::Confirm => {}
            _ => return Err(()),
        }
        let Some(typed) = names.ask(start) else {
            continue;
        };
        let typed = name::sanitise(&typed);
        match check(&typed) {
            Ok(()) => return Ok(typed),
            Err(reason) => {
                let lines = [
                    reason,
                    String::new(),
                    "Cross: try again".into(),
                    format!("Circle: keep {start}"),
                ];
                ui.page(
                    "That name can't be used",
                    &lines.iter().map(String::as_str).collect::<Vec<_>>(),
                );
                if ask_key(ui) == Key::Back {
                    return Err(());
                }
            }
        }
    }
}

impl Ctx<'_> {
    fn store(&self) -> Store {
        Store::new(self.base)
    }

    fn kind(&self) -> Kind {
        Kind::User(self.user)
    }

    /// The PS4 user's profile, asking for their name the first time. The suggestion is
    /// this fork's own name with a number; a name another player here already has, even
    /// in another case, is refused: two profiles one letter of case apart would step on
    /// each other on every offline server they both joined.
    pub fn open_profile(&self, ui: &dyn Ui, names: &dyn NameEntry) -> Result<Profile, GaveUp> {
        let store = self.store();
        let kind = self.kind();
        if let Some(profile) = store.load(kind) {
            return Ok(profile);
        }
        let suggested = name::suggest(|candidate| {
            store
                .players()
                .iter()
                .any(|(_, other)| name::same_ignoring_case(other, candidate))
        });
        let intro = [
            "Each player on this console keeps their own progress, settings",
            "and skin, under the name they choose.",
        ];
        let typed = choose(
            ui,
            names,
            |typed| name_check(&store, kind, typed),
            "Your player name",
            &intro,
            &suggested,
        );
        let profile = Profile::new(typed.unwrap_or_else(|()| suggested.clone()));
        loop {
            match store.save(kind, &profile) {
                Ok(()) => {
                    ui.note(&format!("Nova: {} plays on this console", profile.name));
                    return Ok(profile);
                }
                Err(e) => {
                    ui.page(
                        "The profile could not be saved",
                        &[&e, "", "Cross: try again", "Circle: close Horizon"],
                    );
                    if ask_key(ui) == Key::Back {
                        return Err(GaveUp);
                    }
                }
            }
        }
    }

    /// The profile's page on the home screen: a new name, or the one they have. The
    /// UUID stays, so the progress on this console follows the player; an offline-mode
    /// server, which knows players by their names, will know them by the new one.
    pub fn change_name(&self, ui: &dyn Ui, names: &dyn NameEntry, profile: &Profile) -> Profile {
        let store = self.store();
        let kind = self.kind();
        let line = format!("Playing as {}.", profile.name);
        let intro = [
            line.as_str(),
            "A new name is how servers will see you. Your progress on",
            "this console stays under the same identity.",
        ];
        let Ok(typed) = choose(
            ui,
            names,
            |typed| name_check(&store, kind, typed),
            "Change player name",
            &intro,
            &profile.name,
        ) else {
            return profile.clone();
        };
        let renamed = profile.renamed(typed);
        match store.save(kind, &renamed) {
            Ok(()) => {
                ui.note(&format!("Nova: now playing as {}", renamed.name));
                renamed
            }
            Err(e) => {
                ui.page("The profile could not be saved", &[&e, "", "Circle: back"]);
                let _ = ask_key(ui);
                profile.clone()
            }
        }
    }

    /// The game files: in place, brought by the player, or (when this build may)
    /// downloaded. `false`: the player closed the launcher.
    pub fn files(&self, ui: &dyn Ui) -> bool {
        while !(self.prepared)() {
            match self.files_page(ui) {
                None => return false,
                Some(FilesChoice::Check) => {}
                Some(FilesChoice::Download) => {
                    let _ = self.download(ui);
                }
                Some(FilesChoice::CopyFromUsb) => {
                    let _ = self.copy_from_usb(ui);
                }
            }
        }
        ui.note("Nova: the game files are ready");
        true
    }

    /// What the player chose to do about the missing files. `None`: they closed.
    fn files_page(&self, ui: &dyn Ui) -> Option<FilesChoice> {
        // What the console actually sees at the places the files may live: a folder that
        // is there without its manifest is a copy in the wrong shape, not nothing at all.
        let placed: Vec<String> = crate::resources_report(self.base)
            .into_iter()
            .filter(|(_, marked)| !marked)
            .map(|(dir, _)| format!("   there, but no manifest yet: {}", dir.display()))
            .collect();
        // The player who opted in before (HORIZON_NOVA_DOWNLOAD=1) gets Download first.
        let mut choice = if self.download_allowed { 1 } else { 2 };
        loop {
            let rows: Vec<String> = vec![
                row(choice, 0, "Copy ready files from a USB drive"),
                row(choice, 1, "Download from Mojang's servers"),
                row(choice, 2, "Check the files again"),
            ];
            let mut lines: Vec<String> = vec![
                "Nova looks for a folder holding horizon-resources.json, at:".into(),
                "   /data/horizon/resources/<version>".into(),
                "   a USB drive's horizon/resources/<version> or resources/<version>".into(),
                String::new(),
            ];
            lines.extend(placed.iter().cloned());
            if !placed.is_empty() {
                lines.push(String::new());
            }
            lines.push("The manifest is what a PC's Horizon launcher writes when it".into());
            lines.push("prepares the folder; a plain copy of .minecraft will not be found.".into());
            lines.push(String::new());
            lines.extend(rows.iter().cloned());
            lines.push(String::new());
            lines.push("Up/Down: choose   Cross: select   Circle: close Horizon".into());
            let shown: Vec<&str> = lines.iter().map(|line| line.as_str()).collect();
            ui.page("The game files are missing", &shown);
            match ui.key() {
                Some(Key::Up) => choice = (choice + 2) % 3,
                Some(Key::Down) => choice = (choice + 1) % 3,
                Some(Key::Confirm) => {
                    return Some(match choice {
                        0 => FilesChoice::CopyFromUsb,
                        1 => FilesChoice::Download,
                        _ => FilesChoice::Check,
                    });
                }
                Some(Key::Back) => return None,
                _ => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    /// The player's own ready files, copied whole from a USB drive onto the console, so
    /// the drive can go back to the PC. The copy swaps in at the end: a stopped one
    /// leaves the console's files as they were.
    fn copy_from_usb(&self, ui: &dyn Ui) -> bool {
        ui.note("Nova: copying the game files from USB");
        loop {
            let step = std::sync::Mutex::new(None::<Step>);
            let shown = std::sync::Mutex::new(String::new());
            let (result, cancelled) = in_background(
                ui,
                &|cancel: &AtomicBool| {
                    (self.copy)(cancel, &|now| {
                        *step.lock().unwrap_or_else(|e| e.into_inner()) = Some(now)
                    })
                },
                &|| {
                    let now = step.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    let text = describe(now.as_ref());
                    let stop = match now {
                        Some(Step::Copying { .. }) => "Circle: stop",
                        _ => "Almost done. Please wait.",
                    };
                    let mut shown = shown.lock().unwrap_or_else(|e| e.into_inner());
                    if *shown != text {
                        ui.page("Copying the game files from USB", &[&text, "", stop]);
                        *shown = text;
                    }
                },
            );
            match result {
                Ok(()) => return true,
                Err(e) => {
                    ui.note(&format!("Nova: no game files: {e}"));
                    let (title, text) = if cancelled {
                        ("Stopped", crate::setup::fetch::CANCELLED)
                    } else {
                        ("The copy didn't work", e.as_str())
                    };
                    ui.page(title, &[text, "", "Cross: try again", "Circle: back to the files"]);
                    if ask_key(ui) == Key::Back {
                        return false;
                    }
                }
            }
        }
    }

    /// The base port's own installer, unchanged but for who it is for: the files
    /// Mojang's public servers give anyone, with the ownership check's place taken by
    /// this build's own opt-in.
    fn download(&self, ui: &dyn Ui) -> bool {
        ui.note("Nova: getting the game files");
        loop {
            let step = std::sync::Mutex::new(None::<Step>);
            let shown = std::sync::Mutex::new(String::new());
            let (result, cancelled) = in_background(
                ui,
                &|cancel: &AtomicBool| {
                    (self.install)(cancel, &|now| {
                        *step.lock().unwrap_or_else(|e| e.into_inner()) = Some(now)
                    })
                },
                &|| {
                    let now = step.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    let text = describe(now.as_ref());
                    let stop = match now {
                        Some(Step::Assembling(_) | Step::Sounds(_) | Step::Packing) => {
                            "Almost done. Please wait."
                        }
                        _ => "Circle: stop",
                    };
                    let mut shown = shown.lock().unwrap_or_else(|e| e.into_inner());
                    if *shown != text {
                        ui.page("Getting Minecraft from Mojang", &[&text, "", stop]);
                        *shown = text;
                    }
                },
            );
            match result {
                Ok(()) => return true,
                Err(e) => {
                    ui.note(&format!("Nova: no game files: {e}"));
                    let title = if cancelled {
                        "Stopped"
                    } else {
                        "The download didn't work"
                    };
                    let text = if cancelled {
                        crate::setup::fetch::CANCELLED
                    } else {
                        e.as_str()
                    };
                    ui.page(
                        title,
                        &[text, "", "Cross: try again", "Circle: back to the files"],
                    );
                    if ask_key(ui) == Key::Back {
                        return false;
                    }
                }
            }
        }
    }
}

enum FilesChoice {
    CopyFromUsb,
    Download,
    Check,
}

/// The console's own keyboard for the launcher: the system's IME dialog over the pad
/// (`crate::keyboard`), which the system draws over the pages.
#[cfg(target_vendor = "sony")]
struct Ime;

#[cfg(target_vendor = "sony")]
impl NameEntry for Ime {
    fn ask(&self, initial: &str) -> Option<String> {
        use horizon_client_input::gamepad::system_keyboard::{Answer, Request, SystemKeyboard};
        let request = Request {
            text: initial,
            max_length: name::MAX,
            lines: false,
        };
        if !crate::keyboard::ORBIS.open(&request) {
            return None;
        }
        let answer = loop {
            match crate::keyboard::ORBIS.poll() {
                Answer::Typing => std::thread::sleep(Duration::from_millis(50)),
                done => break done,
            }
        };
        release_the_closing_button();
        match answer {
            Answer::Done(text) => Some(text),
            Answer::Closed | Answer::Typing => None,
        }
    }
}

/// The button that closed the keyboard is not the game's (`keyboard::takes_pad`); let
/// it go before the launcher reads the pad again.
#[cfg(target_vendor = "sony")]
fn release_the_closing_button() {
    use horizon_client_input::gamepad::fallback::FallbackBackend;
    loop {
        let held = crate::DUALSHOCK4_BACKEND
            .poll()
            .is_some_and(|(state, _)| state.buttons != 0);
        if !crate::keyboard::takes_pad(held) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The whole first start in Nova's own way (NOTICE.md): the PS4 user's profile, their
/// game files, and the home screen with the profile's page instead of a sign-in's.
/// `None`: the player closed it.
#[cfg(target_vendor = "sony")]
pub fn first_start(
    stores: [&(dyn crate::home::store::Store + Sync); crate::home::store::SOURCES.len()],
) -> Option<Vec<std::ffi::OsString>> {
    use crate::setup::first_start::Ui;
    let base = crate::data_dir();
    let marked = |dir: &Path| dir.join("horizon-resources.json").is_file();
    let target = crate::prepared_resources_dir(&base);
    let resources = || crate::default_resources_dir(&base, marked);
    let install: Install<'_> = &|cancel, step| {
        let facts = crate::find_external_file(crate::setup::FACTS)
            .ok_or_else(|| format!("This package is missing {}.", crate::setup::FACTS))?;
        let source = crate::setup::fetch::Source::mojang()?;
        let tell = |line: &str| crate::note(&format!("Nova: {line}"));
        crate::setup::install(&source, &facts, &base, &target, cancel, step, &tell)
    };
    let copy: Install<'_> = &|cancel, step| {
        let source = crate::usb_prepared_dir(|dir| dir.join("horizon-resources.json").is_file())
            .ok_or("No USB drive has a prepared folder (horizon/resources/<version>).")?;
        let version = source
            .file_name()
            .ok_or("The USB folder has no name to copy it under.")?
            .to_owned();
        let tell = |line: &str| crate::note(&format!("Nova: {line}"));
        crate::setup::copy_prepared(
            &source,
            &base.join("resources").join(&version),
            cancel,
            step,
            &tell,
        )
    };
    let ctx = Ctx {
        base: &base,
        user: crate::USER_ID.load(std::sync::atomic::Ordering::Relaxed),
        prepared: &|| marked(&resources()),
        install,
        copy,
        download_allowed: download_allowed(),
    };
    let screen = crate::StartScreen {
        canvas: Default::default(),
        keys: Default::default(),
    };
    let mut profile = ctx.open_profile(&screen, &Ime).ok()?;
    if !ctx.files(&screen) {
        return None;
    }
    let mut home = crate::home::Home::new(&base, Some(profile.name.clone()), false);
    home.set_profile(true);
    crate::note("Nova: home screen");
    loop {
        screen.show(|canvas| home.draw(canvas));
        let key = loop {
            if let Some(key) = screen.key() {
                break key;
            }
            std::thread::sleep(Duration::from_millis(16));
        };
        match home.press(key) {
            crate::home::Event::Stay => {}
            crate::home::Event::Play => {
                if !ctx.files(&screen) {
                    continue;
                }
                let dir = ctx.store().folder(ctx.kind());
                super::settings::migrate(&base, &dir);
                let settings = super::launch::first_settings(&base, &dir);
                let launch = super::launch::build(&profile, &base, &resources(), &dir, settings);
                super::launch::apply(&launch);
                return Some(launch.args);
            }
            crate::home::Event::Browse => home.offered(crate::with_progress(
                &screen,
                crate::home::store::SOURCES[home.source].0,
                &|cancel, progress| stores[home.source].list(cancel, progress),
            )),
            crate::home::Event::Install => {
                let Some((id, name)) = home.chosen().map(|o| (o.id.clone(), o.name.clone())) else {
                    continue;
                };
                crate::note(&format!("Nova: installing {id}"));
                let store = stores[home.source];
                let done = crate::with_progress(&screen, &name, &|cancel, progress| {
                    store.install(&id, cancel, progress)
                });
                if let Err(e) = &done {
                    crate::note(&format!("Nova: {id} not installed: {e}"));
                }
                home.was_installed(done);
            }
            crate::home::Event::Remove => {
                if let Some(id) = home.chosen().map(|o| o.id.clone()) {
                    crate::note(&format!("Nova: removing {id}"));
                    home.was_removed(stores[home.source].remove(&id));
                }
            }
            crate::home::Event::Rename => {
                profile = ctx.change_name(&screen, &Ime, &profile);
            }
            // The sign-in's pages are not part of this start; the profile's page is
            // `Rename`'s.
            crate::home::Event::SignIn | crate::home::Event::SignOut => {}
            crate::home::Event::Quit => return None,
        }
        home.set_account(Some(profile.name.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::mock::folder;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

    /// Pages and answers, as the launcher's screen and its keyboard.
    struct Player {
        script: RefCell<VecDeque<(&'static str, Key)>>,
        typed: RefCell<VecDeque<Option<String>>>,
        pages: RefCell<Vec<String>>,
        log: RefCell<String>,
    }

    impl Player {
        fn new(script: &[(&'static str, Key)], typed: &[Option<&str>]) -> Self {
            Self {
                script: RefCell::new(script.iter().copied().collect()),
                typed: RefCell::new(typed.iter().map(|t| t.map(String::from)).collect()),
                pages: RefCell::default(),
                log: RefCell::default(),
            }
        }

        fn saw(&self, text: &str) -> bool {
            self.pages.borrow().iter().any(|p| p.contains(text))
        }
    }

    impl Ui for Player {
        fn page(&self, title: &str, lines: &[&str]) {
            self.pages
                .borrow_mut()
                .push(format!("{title}\n{}", lines.join("\n")));
        }

        fn key(&self) -> Option<Key> {
            let (title, key) = self.script.borrow().front().copied()?;
            let up = self
                .pages
                .borrow()
                .last()
                .is_some_and(|p| p.starts_with(title));
            up.then(|| {
                self.script.borrow_mut().pop_front();
                key
            })
        }

        fn note(&self, line: &str) {
            self.log.borrow_mut().push_str(line);
            self.log.borrow_mut().push('\n');
        }
    }

    impl NameEntry for Player {
        fn ask(&self, _initial: &str) -> Option<String> {
            self.typed.borrow_mut().pop_front().flatten()
        }
    }

    /// The flows' inputs, held for as long as the [`Ctx`] borrows them.
    struct Testbed {
        prepared: Box<dyn Fn() -> bool + Sync>,
        install: Box<dyn Fn(&AtomicBool, &(dyn Fn(Step) + Sync)) -> Result<(), String> + Sync>,
        copy: Box<dyn Fn(&AtomicBool, &(dyn Fn(Step) + Sync)) -> Result<(), String> + Sync>,
    }

    impl Testbed {
        /// Files that are in place, and nothing to install.
        fn always() -> Self {
            Self {
                prepared: Box::new(|| true),
                install: Box::new(|_, _| panic!("install for nobody")),
                copy: Box::new(|_, _| panic!("copy for nobody")),
            }
        }

        fn ctx<'a>(
            &'a self,
            base: &'a std::path::Path,
            user: i32,
            download_allowed: bool,
        ) -> Ctx<'a> {
            Ctx {
                base,
                user,
                prepared: &self.prepared,
                install: &self.install,
                copy: &self.copy,
                download_allowed,
            }
        }
    }

    #[test]
    fn a_first_player_names_themselves_and_comes_back_as_themselves() {
        let base = folder("nova-flow-first");
        let player = Player::new(&[("Your player name", Key::Confirm)], &[Some("Steve")]);
        let bed = Testbed::always();
        let first = bed.ctx(&base, 1, false);
        let profile = first.open_profile(&player, &player).unwrap();
        assert_eq!(profile.name, "Steve");
        assert_eq!(
            profile.uuid,
            super::super::profile::uuid_string(super::super::profile::offline_uuid("Steve"))
        );
        assert_eq!(first.store().load(Kind::User(1)).unwrap().name, "Steve");

        // The same player comes back as themselves, asked nothing.
        let again = Player::new(&[], &[]);
        let profile = first.open_profile(&again, &again).unwrap();
        assert_eq!(profile.name, "Steve");
        assert!(
            again.pages.borrow().is_empty(),
            "nothing is asked a second time"
        );
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_taken_or_wrong_name_is_refused_until_one_that_will_do() {
        let base = folder("nova-flow-refused");
        // Another console player already has Steve.
        let store = Store::new(&base);
        store
            .save(Kind::User(1), &Profile::new("Steve".into()))
            .unwrap();
        let bed = Testbed::always();
        let second = bed.ctx(&base, 2, false);
        let player = Player::new(
            &[
                ("Your player name", Key::Confirm),
                ("That name can't be used", Key::Confirm),
                ("Your player name", Key::Confirm),
                ("That name can't be used", Key::Confirm),
                ("Your player name", Key::Confirm),
            ],
            &[Some("ab"), Some("steve"), Some("Alex")],
        );
        let profile = second.open_profile(&player, &player).unwrap();
        assert_eq!(profile.name, "Alex");
        assert!(player.saw("at least 3 characters"), "why, said the page");
        assert!(player.saw("another player's name"));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn the_suggestion_stands_when_the_player_takes_it() {
        let base = folder("nova-flow-suggest");
        let bed = Testbed::always();
        let first = bed.ctx(&base, 1, false);
        let player = Player::new(&[("Your player name", Key::Back)], &[]);
        let profile = first.open_profile(&player, &player).unwrap();
        assert_eq!(profile.name, "Nova");
        // A second player gets the numbered name.
        let bed = Testbed::always();
        let second = bed.ctx(&base, 2, false);
        let player = Player::new(&[("Your player name", Key::Back)], &[]);
        let profile = second.open_profile(&player, &player).unwrap();
        assert_eq!(profile.name, "Nova2");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn files_come_when_the_player_brings_them_and_circle_closes() {
        let base = folder("nova-flow-files");
        // Twice missing, then there: the player checked, brought them, checked again.
        let checks = AtomicU32::new(0);
        let bed = Testbed {
            prepared: Box::new(move || checks.fetch_add(1, Relaxed) >= 2),
            install: Box::new(|_, _| panic!("nothing is downloaded by import")),
            ..Testbed::always()
        };
        let ctx = bed.ctx(&base, 1, false);
        let player = Player::new(
            &[
                ("The game files are missing", Key::Confirm),
                ("The game files are missing", Key::Confirm),
            ],
            &[],
        );
        assert!(ctx.files(&player));
        assert!(
            player.saw("/data/horizon/resources/"),
            "the page says where they go"
        );

        // And Circle closes.
        let never = Testbed {
            prepared: Box::new(|| false),
            install: Box::new(|_, _| panic!("nothing is downloaded by import")),
            ..Testbed::always()
        };
        let ctx = never.ctx(&base, 1, false);
        let player = Player::new(&[("The game files are missing", Key::Back)], &[]);
        assert!(!ctx.files(&player));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_download_that_fails_once_tries_again_when_asked() {
        let base = folder("nova-flow-download");
        let calls = std::sync::Arc::new(AtomicU32::new(0));
        let seen_by_install = std::sync::Arc::clone(&calls);
        let bed = Testbed {
            prepared: Box::new(move || calls.load(Relaxed) >= 2),
            install: Box::new(move |_: &AtomicBool, _: &(dyn Fn(Step) + Sync)| {
                if seen_by_install.fetch_add(1, Relaxed) == 0 {
                    Err("The connection dropped.".into())
                } else {
                    Ok(())
                }
            }),
            ..Testbed::always()
        };
        let ctx = bed.ctx(&base, 1, true);
        let player = Player::new(
            &[
                ("The game files are missing", Key::Confirm),
                ("The download didn't work", Key::Confirm),
            ],
            &[],
        );
        assert!(ctx.files(&player));
        assert!(
            player.saw("Download from Mojang"),
            "only when this build may"
        );
        assert!(player.saw("The connection dropped."));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn renaming_keeps_the_identity_and_going_back_keeps_the_name() {
        let base = folder("nova-flow-rename");
        let bed = Testbed::always();
        let ctx = bed.ctx(&base, 1, false);
        let steve = Profile::new("Steve".into());
        ctx.store().save(ctx.kind(), &steve).unwrap();

        let player = Player::new(
            &[("Change player name", Key::Confirm)],
            &[Some("Steve_Was_Here")],
        );
        let renamed = ctx.change_name(&player, &player, &steve);
        assert_eq!(renamed.name, "Steve_Was_Here");
        assert_eq!(
            renamed.uuid, steve.uuid,
            "the identity, so the progress, stays"
        );
        assert_eq!(ctx.store().load(ctx.kind()).unwrap().name, "Steve_Was_Here");

        let player = Player::new(&[("Change player name", Key::Back)], &[]);
        let same = ctx.change_name(&player, &player, &renamed);
        assert_eq!(
            same.name, "Steve_Was_Here",
            "Circle keeps the name they have"
        );
        std::fs::remove_dir_all(base).unwrap();
    }
}
