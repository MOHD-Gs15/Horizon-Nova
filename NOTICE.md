# Horizon Nova — NOTICE

Horizon Nova is a fork of Comma-off/Horizon-on-PS4, which is itself a port of
horizon-rust/horizon (Minecraft: Java Edition 26.3 rewritten in Rust). All code in
this repository remains licensed **LGPL-3.0-or-later** (with earlier code also
available under MIT), exactly as the upstream projects distribute it. No license
terms are changed by this fork.

## Changes made by this fork (kept up to date as they land)

1. **Offline profiles instead of Microsoft sign-in.**
   The base port's account flow (`crates/horizon-ps4/src/setup/msa.rs`, `first_start.rs`,
   `fetch.rs`) performs a Microsoft device sign-in and a Minecraft ownership check before
   downloading game files. Nova replaces it with an offline profile: a player name chosen
   on the console, a custom skin and cape from `/data/horizon`, and no Microsoft network
   calls at all. Game assets are imported by the user from their own copy of
   Minecraft: Java Edition (FTP into `/data/horizon/resources`), never distributed by us.
   *Implemented* in `crates/horizon-ps4/src/nova/` (`profile`, `name`, `launch`, `flow`,
   `settings`): one profile per PS4 user under `/data/horizon/profiles`, written atomically
   (0600, temp + fsync + rename), a vanilla offline UUID that stays across renames, name rules
   and case-collision checks as the game's own, per-profile settings through the engine's
   `--player-dir`, skin/cape through its `HORIZON_OFFLINE_*` variables, a profile page in
   the launcher's Account screen, and `HORIZON_NOVA_MSA=1` as a temporary way back to the
   base port's flow. The base port's own `servers.dat` and `options.txt` are taken for a
   profile's first launch, so a player of the base port keeps their server list (M2).
   The wiring is three lines in `first_start` plus a `Rename` arm
   (`crates/horizon-ps4/src/lib.rs`, `home/mod.rs`); the MSA path itself is unchanged.

2. **Firmware 12.52 support.**
   The base port is tested only on firmware 13.52 (PS4 Pro, GoldHEN). Nova targets
   firmware 12.52 as well. The port links libkernel dynamically by symbol name, so the
   work here is a symbol audit (see `docs/` in the fork's tooling) rather than an
   offsets rewrite: every imported `sce*` symbol is verified against a libkernel export
   dump taken from a 12.52 console, and any missing symbols get explicit fallbacks in
   the C shim.

3. **Split screen and same-console multiplayer.**
   Upstream Horizon has split screen in development (`crates/horizon-splitscreen`,
   `split_profiles`, `game/split/`) using one window per player on desktop. Nova maps
   those player views onto viewports of the PS4's single VideoOut framebuffer, wires a
   second DualShock pad through the winit orbis backend, and runs an in-process world
   server with two loopback clients so both players share one console.
   *Stage A done* (M3A): the PS4 C shim opens up to four pads (`rust_orbis_shim.c` — a
   seat table with `horizon_ps4_pads_open` and per-seat read/vibration/lightbar; the old
   single-pad functions stay on seat 0, so winit's touchpad path is untouched), the engine's
   fallback pad trait grows optional per-seat methods with defaults that keep every other
   platform's behavior (`horizon-client-input/src/gamepad/fallback.rs`), the PS4 backend
   reads and rumbles four seats with one lightbar colour each
   (`crates/horizon-ps4/src/lib.rs`), and the no-controllers build's pad router — an empty
   stub upstream — becomes a real multi-pad `PadRouter` over those seats, with the engine's
   own split-screen runtime (`split/pads.rs`, `owners`) unchanged
   (`crates/horizon-client/src/game/interface/pad/mod.rs`).
   *Stage B done* (M3B): a platform rule keeps the console to its single window —
   on orbis every seat lands in Window 1 (`set_window` clamps it, the Setup and
   bumper choices offer only a place inside it, `HORIZON_SPLIT_WINDOWS` is
   ignored, and `sync_surfaces` never attempts a second window: winit-orbis
   would hand one out, and two headless surfaces would present into the same
   VideoOut). The engine's own shared-window path then lays the players out
   (`split_layout`) and the Window 1 compositor draws their views — desktop
   behavior unchanged (`split/windows.rs`, `split/mod.rs`).

4. **Branding and distribution.**
   The project's icon is Horizon Nova's own: the masters in `docs/media/brand/`
   (`icon.png` and the SVGs `make_masters.py` writes from it) replace Horizon's H, and
   `cargo run -p xtask -- icons` renders them into every place the platforms use
   (`packaging/icons/`, the game's window icon, the avatars). On the console,
   `ps4/branding/make_logo.py` draws the same icon into the package's `icon0.png` and the
   README's wordmark. The in-game loading overlay still draws Horizon's H
   (`loading_mark.rs`), unchanged.
   Releases of this fork are published from its own repository under the name
   "Horizon Nova". Credit and thanks: the Horizon team (horizon-rust/horizon) and
   Comma-off (Horizon-on-PS4) made this possible.

5. **Reproducible builds and cloud builds.**
   This fork documents a verified, pinned build recipe (`docs/BUILD_RECIPE.md`) for
   the SDK bundle, the OpenOrbis v0.5.4 stub modules, libssl 1.1, the ps4-vkloader
   library and the Rust nightly toolchain, and adds a GitHub Actions workflow
   (`.github/workflows/nova-ps4-build.yml`) that builds the hello, smoke and game
   packages on GitHub's runners, on every push of a `nova/*` branch and on demand.
   No upstream code is changed by this.

## Compliance

- The LGPL-3.0-or-later license text is kept in [LICENSE](LICENSE) unchanged.
- Changes to LGPL-covered files are documented above and by the git history of this fork.
- This project is unofficial, not made or endorsed by the Horizon Team, and not
  affiliated with or approved by Sony Interactive Entertainment, Mojang or Microsoft.
- It contains no Minecraft files and never will.
