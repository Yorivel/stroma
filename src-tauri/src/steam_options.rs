//! A game's Launch Options in Steam, set by Stroma when the user asks for it ("Set Up in Steam"): what its mods need when
//! Steam starts it.
//!
//! - Stroma's line, for a game Steam has to start through Stroma (`steam_start.rs`, Skyrim).
//! - The arguments its mods need (Cyberpunk's `-modded` for its `REDmod`s), for a game with the folder DLL.
//!
//! Steam has no command for this: they are in its `localconfig.vdf`, which it reads when it starts and writes over while it
//! runs. So Steam is closed as its own Exit does, the one value is changed and nothing else in the file, and Steam is started
//! again. Never while a game runs or Steam updates one. What the user has in there stays, and when all that is needed is in
//! there already nothing is touched. What Stroma added is noted, so that taking it out leaves the user's own.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

use crate::desktop;
use crate::error::{io, Error, Result};
use crate::files::{write_atomic, Document};
use crate::games::{steam, vdf, ManagedGame, Outside};
use crate::steam_start::{self, is_through_stroma};
use crate::user_data::UserData;

/// Where Steam keeps its state, in the user's registry.
const KEY: &str = r"Software\Valve\Steam";
/// The keys down to the apps in `localconfig.vdf`, and the one in each app's.
const APPS: [&str; 5] = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"];
const OPTIONS: &str = "LaunchOptions";
/// "Enable the Steam Overlay while in-game" (`0`: off): a game's own, in a second `apps` at the top of the file (not
/// [`APPS`]), and the one for all games.
const OVERLAY: &str = "OverlayAppEnable";
const OVERLAY_ALL: &str = "EnableGameOverlay";
/// How long Steam may take to close (it saves to its cloud first), and to be there again.
const CLOSES: Duration = Duration::from_mins(1);
const COMES_BACK: Duration = Duration::from_mins(1);
/// How long one that takes longer is still waited for, to start it again.
const CLOSES_LATE: Duration = Duration::from_mins(15);
/// A Steam id is an account's number and this.
const ID_BASE: u64 = 76_561_197_960_265_728;

/// How a game's Launch Options are, for the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Something its mods need isn't in there.
    Missing,
    /// All is, and at least a part of it is Stroma's, which can take it out.
    Ours,
    /// All is, put there by the user.
    Theirs,
}

/// What Stroma put into the Launch Options of games (`User\Steam Options.toml`).
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Added {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    game: Vec<AddedTo>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct AddedTo {
    app_id: u32,
    account: u32,
    arguments: Vec<String>,
}

impl Document for Added {
    const HEADER: &'static str =
        "What Stroma added to games' Launch Options in Steam, so that it can take it out again.\n\
                                  Without this file it leaves them as they are.";
    const NOTES: &'static [(&'static str, &'static str)] =
        &[("app-id", "The game's number in Steam, and the Steam account's.")];
}

impl Added {
    fn file(data: &UserData) -> PathBuf {
        data.user().join("Steam Options.toml")
    }

    fn of(&self, app_id: u32, account: u32) -> &[String] {
        self.game.iter().find(|g| (g.app_id, g.account) == (app_id, account)).map_or(&[], |g| &g.arguments)
    }

    fn set(&mut self, app_id: u32, account: u32, arguments: Vec<String>) {
        self.game.retain(|g| (g.app_id, g.account) != (app_id, account));
        if !arguments.is_empty() {
            self.game.push(AddedTo { app_id, account, arguments });
        }
    }
}

/// An argument without its dashes and letters' case: `-modded` and `--modded` are the same to a game.
fn bare(argument: &str) -> String {
    argument.trim_start_matches('-').to_lowercase()
}

fn has(options: &str, argument: &str) -> bool {
    options.split_whitespace().any(|word| bare(word) == bare(argument))
}

/// `options` with those of `arguments` that aren't in it at its end, and which those are.
fn with_arguments(options: &str, arguments: &[String]) -> (String, Vec<String>) {
    let missing: Vec<String> = arguments.iter().filter(|a| !has(options, a)).cloned().collect();
    let all = std::iter::once(options.trim_end()).filter(|o| !o.is_empty()).chain(missing.iter().map(String::as_str));
    if missing.is_empty() {
        return (options.to_owned(), missing);
    }
    (all.collect::<Vec<_>>().join(" "), missing)
}

/// `options` without `arguments`, each taken out once, from the end.
fn without_arguments(options: &str, arguments: &[String]) -> String {
    let mut options = options.to_owned();
    for argument in arguments {
        let is_word = |at: usize| {
            let after = options[at + argument.len()..].chars().next();
            options[..at].chars().next_back().is_none_or(char::is_whitespace) && after.is_none_or(char::is_whitespace)
        };
        if let Some((at, _)) = options.rmatch_indices(argument.as_str()).find(|(at, _)| is_word(*at)) {
            let (before, after) = (options[..at].trim_end(), options[at + argument.len()..].trim_start());
            options = if before.is_empty() || after.is_empty() {
                [before, after].concat()
            } else {
                format!("{before} {after}")
            };
        }
    }
    options
}

/// Where Stroma's part of `options` is: `"...\Stroma.exe" --launch`.
fn lines_place(options: &str) -> Option<std::ops::Range<usize>> {
    let end = options.to_ascii_lowercase().find(steam_start::ARG)? + steam_start::ARG.len();
    let before = options[..end - steam_start::ARG.len()].trim_end();
    let from = match before.strip_suffix('"') {
        Some(quoted) => quoted.rfind('"')?,
        None => before.rfind(char::is_whitespace).map_or(0, |at| at + 1),
    };
    before[from..].to_ascii_lowercase().contains("stroma.exe").then_some(from..end)
}

/// `options` with Stroma's `line` in it: around what the user has Steam start, before their arguments.
fn with_line(options: &str, line: &str) -> String {
    let command = "%command%";
    let ours = line.strip_suffix(command).unwrap_or(line).trim_end();
    if let Some(old) = lines_place(options) {
        return [&options[..old.start], ours, &options[old.end..]].concat();
    }
    let options = options.trim();
    match options.find(command) {
        Some(at) => format!("{}{ours} {}", &options[..at], &options[at..]),
        None if options.is_empty() => line.to_owned(),
        None => format!("{line} {options}"),
    }
}

/// `options` without Stroma's line.
fn without_line(options: &str) -> String {
    let Some(ours) = lines_place(options) else { return options.to_owned() };
    let left = [&options[..ours.start], options[ours.end..].trim_start()].concat();
    // (`%command% -x` alone is what `-x` is)
    let left = left.trim();
    left.strip_prefix("%command%").map_or(left, str::trim_start).to_owned()
}

/// Whether `options` have Stroma's line and the Stroma it names is there.
fn has_working_line(options: &str) -> bool {
    let exe = lines_place(options).map(|at| options[at].trim_end_matches(steam_start::ARG).trim().trim_matches('"'));
    is_through_stroma(options) && exe.is_some_and(|exe| Path::new(exe).is_file())
}

/// What a game needs in its Launch Options.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Needs {
    /// Stroma's line.
    Line(String),
    /// These arguments (none: nothing, or no longer).
    Arguments(Vec<String>),
}

impl Needs {
    fn of(game: &ManagedGame) -> Result<Self> {
        if game.is_through_steam() {
            let exe = std::env::current_exe().map_err(io("find", "Stroma.exe"))?;
            return Ok(Self::Line(steam_start::line(&exe)));
        }
        let mods = if game.outside() == Outside::On { crate::folder_dll::arguments(&game.setup) } else { Vec::new() };
        // (the store's own launcher, which would stand between Steam and the game, is skipped with them)
        let skip = game.plugin().map_or(&[][..], stroma_game_api::GamePlugin::store_arguments);
        let skip = skip.iter().filter(|_| !mods.is_empty()).map(|&a| a.to_owned());
        Ok(Self::Arguments(skip.chain(mods.iter().cloned()).collect()))
    }

    /// How `options` are, of which Stroma added `added`.
    fn state(&self, options: &str, added: &[String], needed: &[String]) -> Option<State> {
        match self {
            Self::Line(_) if has_working_line(options) => Some(State::Ours),
            Self::Line(_) => Some(State::Missing),
            Self::Arguments(_) if needed.iter().any(|a| !has(options, a)) => Some(State::Missing),
            Self::Arguments(_) if added.iter().any(|a| has(options, a)) => Some(State::Ours),
            Self::Arguments(_) => (!needed.is_empty()).then_some(State::Theirs),
        }
    }
}

/// Steam on this PC, and the account that is signed in (else the last one).
#[derive(Debug, Clone)]
pub struct Steam {
    folder: PathBuf,
    account: u32,
}

impl Steam {
    pub fn locate() -> Option<Self> {
        let folder = steam::steam_folder()?;
        let account = signed_in().or_else(|| last_account(&folder))?;
        Some(Self { folder, account })
    }

    fn config(&self) -> PathBuf {
        self.folder.join("userdata").join(self.account.to_string()).join(r"config\localconfig.vdf")
    }

    /// The Launch Options in the text of `localconfig.vdf`; None when it isn't one.
    fn options(text: &str, app_id: u32) -> Option<String> {
        let file = vdf::parse(text)?;
        let apps = APPS.iter().try_fold(&file, |at, key| at.get(key))?;
        Some(apps.get(&app_id.to_string()).and_then(|app| app.str(OPTIONS)).unwrap_or_default().to_owned())
    }

    /// Whether the user has Steam's overlay on for the game `app_id`. On as well when Steam's file can't tell: Steam's default.
    pub fn overlay_on(&self, app_id: u32) -> bool {
        std::fs::read_to_string(self.config()).map_or(true, |text| Self::overlay_in(&text, app_id))
    }

    /// [`Self::overlay_on`] by the text of `localconfig.vdf`: the game's own setting, else the one for all games.
    fn overlay_in(text: &str, app_id: u32) -> bool {
        let file = vdf::parse(text);
        let Some(store) = file.as_ref().and_then(|file| file.get(APPS[0])) else { return true };
        let own = store.get("apps").and_then(|apps| apps.get(&app_id.to_string())?.str(OVERLAY));
        own.or_else(|| store.get("system")?.str(OVERLAY_ALL)) != Some("0")
    }

    /// How `game`'s Launch Options are; None when nothing is needed there, or Steam's file can't tell.
    pub fn state(&self, data: &UserData, game: &ManagedGame) -> Option<State> {
        let app_id = game.steam_app_id()?;
        let needs = Needs::of(game).ok()?;
        let added = Added::read_or_default(&Added::file(data));
        let added = added.of(app_id, self.account);
        let mods = crate::folder_dll::arguments(&game.setup);
        if needs == Needs::Arguments(Vec::new()) && added.is_empty() {
            return None;
        }
        let options = Self::options(&std::fs::read_to_string(self.config()).ok()?, app_id)?;
        let needed = if matches!(needs, Needs::Arguments(ref all) if !all.is_empty()) { mods } else { Vec::new() };
        needs.state(&options, added, &needed)
    }
}

/// Whether Steam is being restarted: no game can be started then ([`is_restarting`]).
static RESTARTING: AtomicBool = AtomicBool::new(false);

/// Whether Stroma restarts Steam at the moment.
pub fn is_restarting() -> bool {
    RESTARTING.load(Ordering::SeqCst)
}

/// While it is there, [`is_restarting`].
struct Restart;

impl Restart {
    fn begin() -> Result<Self> {
        if RESTARTING.swap(true, Ordering::SeqCst) {
            return Err(Error::refused("Steam", "Launch Options", "Steam is restarting already"));
        }
        Ok(Self)
    }
}

impl Drop for Restart {
    fn drop(&mut self) {
        RESTARTING.store(false, Ordering::SeqCst);
    }
}

/// When `file` was last written; None while it can't be asked.
fn written(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).and_then(|m| m.modified()).ok()
}

/// The signed-in account, or the last one: Steam's note of it stays when it closes.
fn signed_in() -> Option<u32> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(format!(r"{KEY}\ActiveProcess")).ok()?;
    key.get_value::<u32, _>("ActiveUser").ok().filter(|&account| account != 0)
}

/// The account that was signed in last, from `config\loginusers.vdf`.
fn last_account(steam: &Path) -> Option<u32> {
    let file = vdf::parse(&std::fs::read_to_string(steam.join(r"config\loginusers.vdf")).ok()?)?;
    let when = |user: &vdf::Value| {
        let time = user.str("timestamp").and_then(|t| t.parse::<u64>().ok()).unwrap_or(0);
        (user.str("MostRecent") == Some("1"), time)
    };
    let (id, _) = file.get("users")?.pairs().iter().max_by_key(|(_, user)| when(user))?;
    u32::try_from(id.parse::<u64>().ok()?.checked_sub(ID_BASE)?).ok()
}

/// Why Steam can't be closed now: it runs a game, or updates one.
fn busy() -> Option<&'static str> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(KEY).ok()?;
    let apps = key.open_subkey("Apps").ok();
    let any = |what: &str| {
        apps.as_ref().is_some_and(|apps| {
            let is_set =
                |id: String| apps.open_subkey(id).and_then(|a| a.get_value::<u32, _>(what)).is_ok_and(|v| v != 0);
            apps.enum_keys().filter_map(std::result::Result::ok).any(is_set)
        })
    };
    if key.get_value::<u32, _>("RunningAppID").is_ok_and(|id| id != 0) || any("Running") {
        Some("a game is running. Close it first, as Steam has to restart")
    } else if any("Updating") {
        Some("it is updating a game. Try again when that is done, as Steam has to restart")
    } else {
        None
    }
}

/// What to do with the Launch Options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    SetUp,
    TakeOut,
}

/// `text` (a `localconfig.vdf`) with `change` made for the games `of`, and `added` brought up to date; None when there is
/// nothing to change.
fn changed(text: &str, account: u32, of: &[(u32, Needs)], change: Change, added: &mut Added) -> Result<Option<String>> {
    let unknown = || Error::refused("Steam", "Launch Options", "Steam's file isn't as expected, so it was left alone");
    let mut now = text.to_owned();
    for (app_id, needs) in of {
        let options = Steam::options(&now, *app_id).ok_or_else(unknown)?;
        let ours = added.of(*app_id, account).to_vec();
        let (new, ours) = match (needs, change) {
            (Needs::Line(_), Change::SetUp) if has_working_line(&options) => (options.clone(), ours),
            (Needs::Line(line), Change::SetUp) => (with_line(&options, line), ours),
            (Needs::Line(_), Change::TakeOut) => (without_line(&options), ours),
            (Needs::Arguments(all), Change::SetUp) => {
                let (new, more) = with_arguments(&options, all);
                (new, ours.into_iter().filter(|a| has(&options, a)).chain(more).collect())
            }
            (Needs::Arguments(_), Change::TakeOut) => (without_arguments(&options, &ours), Vec::new()),
        };
        added.set(*app_id, account, ours);
        if new != options {
            let app = app_id.to_string();
            let path = [&APPS[..], &[&app, OPTIONS]].concat();
            now = vdf::set(&now, &path, APPS.len(), &new).ok_or_else(unknown)?;
        }
    }
    Ok((now != text).then_some(now))
}

/// Closes Steam if it runs, and starts it again when this goes.
struct Closed(Option<PathBuf>);

impl Closed {
    fn close(steam: &Path) -> Result<Self> {
        let exe = steam.join("steam.exe");
        let Some(process) = desktop::process_of(&exe) else {
            // (it would write its own over what is changed)
            return if desktop::exe_runs(&exe) {
                Err(Error::refused(
                    "Steam",
                    "Launch Options",
                    "it can't be closed from here: does it run as administrator?",
                ))
            } else {
                Ok(Self(None))
            };
        };
        if let Some(reason) = busy() {
            return Err(Error::refused("Steam", "Launch Options", reason));
        }
        log::info!("steam: closed for its Launch Options");
        std::process::Command::new(&exe).arg("-shutdown").spawn().map_err(io("start", &exe))?;
        if !process.wait(CLOSES) {
            // (it was asked to, and may yet)
            std::thread::spawn(move || {
                if process.wait(CLOSES_LATE) {
                    drop(Self(Some(exe)));
                }
            });
            let reason = "it takes long to close, so nothing was changed. Is it asking something? Once it has closed, \
                          Stroma starts it again";
            return Err(Error::refused("Steam", "Launch Options", reason));
        }
        Ok(Self(Some(exe)))
    }
}

impl Drop for Closed {
    fn drop(&mut self) {
        if let Some(exe) = self.0.take() {
            log::info!("steam: started again");
            desktop::open_url(&exe.display().to_string());
        }
    }
}

/// What `game` needs in its Launch Options, for the user to put in there by hand.
pub fn by_hand(game: &ManagedGame) -> Result<String> {
    Ok(match Needs::of(game)? {
        Needs::Line(line) => line,
        Needs::Arguments(all) => all.join(" "),
    })
}

/// A game's Launch Options as they are, and as a [`change`] would leave them (the same: nothing to do).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Preview {
    now: String,
    then: String,
}

impl std::fmt::Display for Preview {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let shown = |options: &str| if options.is_empty() { "(empty)".to_owned() } else { options.to_owned() };
        write!(f, "Now: {}\nAfter this: {}", shown(&self.now), shown(&self.then))
    }
}

/// What [`change`] would do to `game`'s Launch Options, to show before it is agreed to.
///
/// # Errors
/// Steam isn't there, or its file is unreadable or not as expected.
pub fn preview(data: &UserData, game: &ManagedGame, change: Change) -> Result<Preview> {
    let steam = Steam::locate().ok_or_else(|| Error::not_found("Steam account", "on this PC"))?;
    let app_id = game.steam_app_id().ok_or_else(|| Error::not_found("Steam game", game.id.to_string()))?;
    let file = steam.config();
    let text = std::fs::read_to_string(&file).map_err(io("read", &file))?;
    preview_of(&text, steam.account, app_id, Needs::of(game)?, change, &mut Added::read_to_change(&Added::file(data))?)
}

fn preview_of(
    text: &str,
    account: u32,
    app_id: u32,
    needs: Needs,
    change: Change,
    added: &mut Added,
) -> Result<Preview> {
    let new = changed(text, account, &[(app_id, needs)], change, added)?;
    let now = Steam::options(text, app_id).unwrap_or_default();
    let then = new.map_or_else(|| now.clone(), |new| Steam::options(&new, app_id).unwrap_or_default());
    Ok(Preview { now, then })
}

/// The games with something of Stroma's in their Launch Options.
pub fn ours(data: &UserData) -> Vec<ManagedGame> {
    let Some(steam) = Steam::locate() else { return Vec::new() };
    let is_ours = |game: &ManagedGame| steam.state(data, game) == Some(State::Ours);
    crate::games::all(data).into_iter().filter(is_ours).collect()
}

/// Sets up or takes out what `games` need in Steam, which restarts for it. Whether anything had to be changed.
///
/// # Errors
/// Steam isn't there, is busy or doesn't close, its file is unreadable or not as expected (nothing was changed then); or
/// Steam put its own back.
pub fn change(data: &UserData, games: &[ManagedGame], change: Change) -> Result<bool> {
    let steam = Steam::locate().ok_or_else(|| Error::not_found("Steam account", "on this PC"))?;
    let needs = |game: &ManagedGame| Needs::of(game).map(|needs| (game.steam_app_id(), needs));
    let of = games.iter().map(needs).collect::<Result<Vec<_>>>()?;
    let of: Vec<(u32, Needs)> = of.into_iter().filter_map(|(id, needs)| Some((id?, needs))).collect();
    apply(data, &steam, &of, change)
}

/// [`change`] for the games `of`, by their numbers in Steam.
fn apply(data: &UserData, steam: &Steam, of: &[(u32, Needs)], change: Change) -> Result<bool> {
    let (file, notes) = (steam.config(), Added::file(data));
    let make = |added: &mut Added| {
        let text = std::fs::read_to_string(&file).map_err(io("read", &file))?;
        let new = changed(&text, steam.account, of, change, added)?;
        Ok::<_, Error>((text, new))
    };
    // (as it is now: nothing to do means Steam isn't touched)
    let mut added = Added::read_to_change(&notes)?;
    if make(&mut added)?.1.is_none() {
        return if notes.is_file() { added.write(&notes).map(|()| false) } else { Ok(false) };
    }
    let _restart = Restart::begin()?;
    if !crate::running::list().is_empty() {
        return Err(Error::refused(
            "Steam",
            "Launch Options",
            "a game is running. Close it first, as Steam has to restart",
        ));
    }
    let closed = Closed::close(&steam.folder)?;
    // (and as Steam left it: it may have written down more)
    let mut added = Added::read_to_change(&notes)?;
    let (text, new) = make(&mut added)?;
    let should = new.clone().unwrap_or_else(|| text.clone());
    if let Some(new) = new {
        write_atomic(
            &data.user().join(format!("Steam's localconfig before ({}).vdf", steam.account)),
            text.as_bytes(),
        )?;
        write_atomic(&file, new.as_bytes())?;
        log::info!(
            "steam: Launch Options changed for {:?}: {change:?}",
            of.iter().map(|(id, _)| id).collect::<Vec<_>>()
        );
    }
    let before = Added::read_to_change(&notes)?;
    added.write(&notes)?;
    if closed.0.is_some() {
        let ours = written(&file);
        drop(closed);
        // (it writes the file once it is signed in and has read it. Its note of who is signed in stays when it closes, so
        // that doesn't tell)
        let since = Instant::now();
        while written(&file) == ours && since.elapsed() < COMES_BACK {
            std::thread::sleep(Duration::from_millis(500));
        }
        // (Steam keeps its settings on its servers too: it may have brought the old ones back)
        let now = std::fs::read_to_string(&file).map_err(io("read", &file))?;
        if !of.iter().all(|(id, _)| Steam::options(&now, *id) == Steam::options(&should, *id)) {
            if change == Change::TakeOut {
                before.write(&notes)?; // (it is Stroma's still)
            }
            let reason = "Steam put its own back. Set them by hand, in the game's properties in Steam";
            return Err(Error::refused("Steam", "Launch Options", reason));
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = r#""C:\My Apps\Stroma.exe" --launch %command%"#;

    fn words(all: &[&str]) -> Vec<String> {
        all.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn arguments_go_in_and_out_and_the_users_own_stay() {
        let needed = words(&["--launcher-skip", "-modded"]);
        // (who has them already, in whatever order and among others: untouched)
        for theirs in [
            "--launcher-skip -skipStartScreen -modded",
            "-Modded  -launcher-skip",
            "a.exe %command% -modded --launcher-skip ",
        ] {
            assert_eq!(with_arguments(theirs, &needed), (theirs.to_owned(), Vec::new()));
        }
        for (before, after, more) in [
            ("", "--launcher-skip -modded", 2),
            ("-skipStartScreen", "-skipStartScreen --launcher-skip -modded", 2),
            ("--launcher-skip %command% -moddedx", "--launcher-skip %command% -moddedx -modded", 1),
        ] {
            let (now, added) = with_arguments(before, &needed);
            assert_eq!((now.as_str(), added.len()), (after, more));
            assert_eq!(without_arguments(&now, &added), before, "and back");
        }
        assert_eq!(without_arguments("-modded -own -moddedx", &needed), "-own -moddedx", "changed meanwhile");
    }

    #[test]
    fn the_line_goes_in_and_out_and_the_users_own_stay() {
        for (before, after) in [
            ("", LINE.to_owned()),
            ("-windowed -x", format!("{LINE} -windowed -x")),
            ("tool.exe %command% -x", format!("tool.exe {LINE} -x")),
        ] {
            let now = with_line(before, LINE);
            assert_eq!(now, after);
            assert!(is_through_stroma(&now));
            assert_eq!(without_line(&now), before, "and back");
        }
        assert_eq!(with_line(r#"a "D:\Old\stroma.exe" --launch %command% -x"#, LINE), format!("a {LINE} -x"), "moved");
        assert_eq!(without_line(r"D:\Old\Stroma.exe --launch %command% -x"), "-x");
        assert_eq!(without_line(r#""D:\Other.exe" --launch %command%"#), r#""D:\Other.exe" --launch %command%"#);
        assert!(!has_working_line(LINE), "no such Stroma");
    }

    #[test]
    fn a_preview_shows_what_a_change_would_leave() {
        let text = |options: &str| {
            let app = format!("\"7\"\n{{\n\"LaunchOptions\"\t\t\"{options}\"\n}}\n");
            let open = APPS.map(|key| format!("\"{key}\"\n{{\n")).concat();
            open + &app + &"}\n".repeat(APPS.len())
        };
        let mut added = Added::default();
        let mut show = |options: &str, change| {
            let needs = Needs::Arguments(words(&["-modded"]));
            let shown = preview_of(&text(options), 1, 7, needs, change, &mut added).unwrap();
            (shown.now, shown.then)
        };
        let pair = |now: &str, then: &str| (now.to_owned(), then.to_owned());
        assert_eq!(show("-modded -x", Change::SetUp), pair("-modded -x", "-modded -x"), "nothing to do");
        assert_eq!(show("-x", Change::SetUp), pair("-x", "-x -modded"));
        assert_eq!(show("-x -modded", Change::TakeOut), pair("-x -modded", "-x"));
    }

    #[test]
    fn the_overlay_as_the_user_has_it() {
        let text = |all: &str, own: &str| {
            format!(
                r#""UserLocalConfigStore" {{ "Software" {{ "Valve" {{ "Steam" {{ "apps" {{ "7" {{ "LastPlayed" "1" }} }} }} }} }}
                "apps" {{ "7" {{ {own} }} }} "system" {{ {all} }} }}"#
            )
        };
        let (off, on) = (r#""OverlayAppEnable" "0""#, r#""OverlayAppEnable" "1""#);
        let all_off = r#""EnableGameOverlay" "0""#;
        assert!(Steam::overlay_in(&text("", ""), 7), "Steam's default");
        assert!(!Steam::overlay_in(&text("", off), 7));
        assert!(Steam::overlay_in(&text("", off), 8), "another game's");
        assert!(!Steam::overlay_in(&text(all_off, ""), 7) && !Steam::overlay_in(&text(all_off, ""), 8), "off for all");
        assert!(Steam::overlay_in(&text(all_off, on), 7), "the game's own comes first");
        assert!(Steam::overlay_in("\"broken", 7), "can't tell");
    }

    #[test]
    fn how_the_options_are() {
        let needs = Needs::Arguments(words(&["--launcher-skip", "-modded"]));
        let mods = words(&["-modded"]);
        assert_eq!(needs.state("--launcher-skip", &[], &mods), Some(State::Missing));
        assert_eq!(needs.state("-modded", &[], &mods), Some(State::Theirs), "the rest is only a convenience");
        assert_eq!(needs.state("-modded", &mods, &mods), Some(State::Ours));
        let none = Needs::Arguments(Vec::new());
        assert_eq!(none.state("-modded", &mods, &[]), Some(State::Ours), "no longer needed, still there");
        assert_eq!(none.state("", &mods, &[]), None);
        assert_eq!(Needs::Line(LINE.into()).state("-x", &[], &[]), Some(State::Missing));
        let here = steam_start::line(&std::env::current_exe().unwrap());
        assert_eq!(has_working_line(&here), here.to_lowercase().contains("stroma.exe"));
    }

    #[test]
    fn steams_file_is_changed_for_the_game_alone() {
        let text = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"1\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-own\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let of = [(1, Needs::Arguments(words(&["-modded"]))), (2, Needs::Line(LINE.into()))];
        let mut added = Added::default();
        let now = changed(text, 7, &of, Change::SetUp, &mut added).unwrap().unwrap();
        assert_eq!(Steam::options(&now, 1).unwrap(), "-own -modded");
        assert_eq!(Steam::options(&now, 2).unwrap(), LINE);
        assert_eq!((added.of(1, 7), added.of(1, 8)), (&words(&["-modded"])[..], &[][..]));
        let out = changed(&now, 7, &of, Change::TakeOut, &mut added).unwrap().unwrap();
        assert_eq!(
            (Steam::options(&out, 1).unwrap(), Steam::options(&out, 2).unwrap()),
            ("-own".into(), String::new())
        );
        assert!(added.game.is_empty());
        // (the user's own -modded isn't Stroma's to take)
        let theirs = text.replace("-own", "-modded");
        assert_eq!(changed(&theirs, 7, &of[..1], Change::SetUp, &mut added).unwrap(), None);
        assert_eq!(changed(&theirs, 7, &of[..1], Change::TakeOut, &mut added).unwrap(), None);
        assert!(changed("\"Other\" { }", 7, &of, Change::SetUp, &mut added).is_err());
    }

    #[test]
    fn the_last_account() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("config")).unwrap();
        let write = |text: &str| std::fs::write(tmp.path().join(r"config\loginusers.vdf"), text).unwrap();
        write(r#""users" { "76561197960265735" { "timestamp" "5" } "76561197960265736" { "timestamp" "9" } }"#);
        assert_eq!(last_account(tmp.path()), Some(8));
        write(
            r#""users" { "76561197960265735" { "MostRecent" "1" "timestamp" "5" } "76561197960265736" { "timestamp" "9" } }"#,
        );
        assert_eq!(last_account(tmp.path()), Some(7));
    }

    /// `STROMA_LOCALCONFIG`: a copy of Steam's own file.
    #[test]
    #[ignore = "reads a copy of a real file"]
    fn a_real_file() {
        let text = std::fs::read_to_string(std::env::var("STROMA_LOCALCONFIG").unwrap()).unwrap();
        for id in [20_900, 292_030, 1_091_500, 3_321_460] {
            println!("overlay of {id}: {}", Steam::overlay_in(&text, id));
        }
        let cyberpunk = [(1_091_500, Needs::Arguments(words(&["--launcher-skip", "-modded"])))];
        assert_eq!(changed(&text, 7, &cyberpunk, Change::SetUp, &mut Added::default()).unwrap(), None, "all there");
        let of = [(489_830, Needs::Line(LINE.into())), (20_900, Needs::Arguments(words(&["-x"])))];
        let mut added = Added::default();
        let start = Instant::now();
        let now = changed(&text, 7, &of, Change::SetUp, &mut added).unwrap().unwrap();
        println!("{:?}, {} -> {} bytes", start.elapsed(), text.len(), now.len());
        let same = |a: &str, b: &str| a.lines().filter(|l| !b.contains(l)).map(str::to_owned).collect::<Vec<_>>();
        println!("new lines: {:?}; gone: {:?}", same(&now, &text), same(&text, &now));
        let back = changed(&now, 7, &of, Change::TakeOut, &mut added).unwrap().unwrap();
        println!("after taking out: new {:?}, gone {:?}", same(&back, &text), same(&text, &back));
    }

    /// The real Steam, restarted twice: an argument that means nothing goes into a game's Launch Options and out again.
    /// `STROMA_STEAM_APP`: the game's number.
    #[test]
    #[ignore = "restarts Steam"]
    fn the_real_steam() {
        let app: u32 = std::env::var("STROMA_STEAM_APP").unwrap().parse().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let data = UserData { dir: tmp.path().to_path_buf() };
        let steam = Steam::locate().unwrap();
        let options = || Steam::options(&std::fs::read_to_string(steam.config()).unwrap(), app).unwrap();
        let (before, of) = (options(), [(app, Needs::Arguments(words(&["-stroma-test"])))]);
        for change in [Change::SetUp, Change::TakeOut] {
            let start = Instant::now();
            // (Steam wrote the file last: what it holds is what Steam has)
            println!(
                "{change:?}: {:?} after {:?}, now {:?}",
                apply(&data, &steam, &of, change),
                start.elapsed(),
                options()
            );
            // (signed in, Steam may bring its own from its servers)
            std::thread::sleep(Duration::from_secs(40));
            println!("40 s later: {:?}", options());
        }
        assert_eq!(options(), before);
    }
}
