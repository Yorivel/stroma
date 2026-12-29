//! Stroma in Windows' shell: Nexus Mods' "Mod Manager Download" links (`nxm://`, #46) and "Install with Stroma" in
//! archives' right-click menu (#36). Both are the current user's keys under `HKEY_CURRENT_USER\Software\Classes`,
//! written here only. the setup's tasks (`Stroma.exe --shell links archives`, on a first install), the Settings page
//! and the interface's offer (at its start and after a Nexus sign-in, until the user says never again) turn them on; the Settings page and the uninstaller (`--shell off`) turn them off.
//!
//! The links go to one program at a time, but Stroma only takes the links of the games it manages: a link for any
//! other game goes on to the program that had the links before (or nowhere, without one) and Stroma stays closed
//! ([`pass_on_others`], before any window).
//!
//! Before taking them from another program, Stroma asks (the setup and the interface
//! name the program), and it keeps that program's command in two values of its own in the `nxm` key: turning Stroma's
//! off gives the links back to it. With nothing to give back, the key goes. A program that took the links from Stroma
//! since keeps them: Stroma only ever gives back what is its own.
//!
//! The archive menu is a verb of `SystemFileAssociations\.<ext>` for each archive Stroma installs, so it shows
//! whichever program opens the archives. It starts `Stroma.exe --install "<archive>"` ([`INSTALL_ARG`]), handed to
//! the running Stroma as any second start is (`commands::open_paths`). Windows 11 lists such verbs under "Show more
//! options".

use std::path::Path;

use serde::Serialize;

use crate::error::Result;

/// `Stroma.exe --shell <what>...`: the setup's tasks (`links`, `archives`) and the uninstaller (`off`). No window.
pub const ARG: &str = "--shell";
/// `Stroma.exe --install "<archive>"`: the archive menu's verb.
pub const INSTALL_ARG: &str = "--install";

/// Who opens Nexus Mods' links now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Links {
    /// Whether it is this Stroma.
    pub ours: bool,
    /// The other program's file name ("Vortex.exe"), when another has them. One that is no longer there has nothing.
    pub other: Option<String>,
}

/// The two integrations as they are, as the Settings page shows them (its keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct State {
    /// Nexus Mods' links open with this Stroma.
    #[serde(rename = "windows-nexus-links")]
    pub links: bool,
    /// "Install with Stroma" shows on archives.
    #[serde(rename = "windows-archive-menu")]
    pub archive_menu: bool,
}

/// The Settings page's rows for them (kept in Windows, not in Settings.toml).
pub const SETTINGS: &[crate::user_data::settings::SettingInfo] = {
    use crate::user_data::settings::{Kind, SettingInfo};
    &[
        SettingInfo {
            key: "windows-nexus-links",
            category: "Downloads",
            title: "Mod Manager Download Opens Stroma",
            description: "The button on Nexus Mods brings a file into the game's downloads, for the games Stroma \
                          manages. Other games' links go on to the program that opened them before, as do all links \
                          when this is turned off.",
            words: "nxm nexus mods links browser website",
            kind: Kind::Bool,
            set_by: "",
        },
        SettingInfo {
            key: "windows-archive-menu",
            category: "Downloads",
            title: "Install with Stroma in File Explorer",
            description: "Adds \"Install with Stroma\" to the right-click menu of .zip, .7z and .rar archives. It \
                          installs the archive into the game Stroma shows.",
            words: "windows context menu integration archive",
            kind: Kind::Bool,
            set_by: "",
        },
    ]
};

/// Both, read from the registry.
pub fn state() -> State {
    State { links: links().ours, archive_menu: archive_menu() }
}

/// Who opens Nexus Mods' links.
pub fn links() -> Links {
    sys::links(&sys::classes())
}

/// Makes Stroma open Nexus Mods' links, keeping the command of the program that had them to give back.
pub fn take_links() -> Result<()> {
    sys::take_links(&sys::classes(), &exe()?)
}

/// Gives Nexus Mods' links back to the program that had them before Stroma (none: nobody has them). Links another
/// program took since stay with it.
pub fn give_back_links() -> Result<()> {
    sys::give_back_links(&sys::classes(), &exe()?)
}

/// Whether "Install with Stroma" shows on archives.
pub fn archive_menu() -> bool {
    sys::archive_menu(&sys::classes())
}

/// Shows or takes away "Install with Stroma" on archives.
pub fn set_archive_menu(on: bool) -> Result<()> {
    sys::set_archive_menu(&sys::classes(), &exe()?, on)
}

/// Passes each link in `args` for a game Stroma doesn't manage (`domains`: the managed games' Nexus Mods names) on to
/// the program that had the links before Stroma, and answers the arguments left. A start with only such links has
/// nothing left: Stroma stays closed. Without such a program they stay Stroma's, which says which game to add (#125).
pub fn pass_on_others(args: Vec<String>, domains: &[String]) -> Vec<String> {
    let Some(previous) = sys::previous_command(&sys::classes()) else { return args };
    let (others, kept) = others(args, domains);
    for link in others {
        let started = sys::start(&previous, &link);
        log::info!("{}: not a game here, passed on to {} ({started:?})", without_key(&link), program(&previous));
    }
    kept
}

/// A link for the log: without what follows its path, the account's key to the download.
fn without_key(link: &str) -> &str {
    link.split(['?', '#']).next().unwrap_or_default()
}

/// `args` split into the links for games not in `domains`, and the rest.
fn others(args: Vec<String>, domains: &[String]) -> (Vec<String>, Vec<String>) {
    args.into_iter()
        .partition(|a| link_domain(a).is_some_and(|domain| !domains.iter().any(|d| d.eq_ignore_ascii_case(domain))))
}

/// The game a "Mod Manager Download" link is for (`nxm://crimsondesert/mods/1/files/2?...` -> "crimsondesert").
fn link_domain(arg: &str) -> Option<&str> {
    let rest = arg.get(..6).filter(|s| s.eq_ignore_ascii_case("nxm://")).map(|_| &arg[6..])?;
    rest.split(['/', '?', '#']).next().filter(|d| !d.is_empty())
}

/// Runs `--shell <what>...` (`links`, `archives`: on; `off`: both off). A failure is skipped (no window to tell it
/// in): the setup goes on, and the Settings page shows what is on.
pub fn run(args: &[String]) {
    for what in args.iter().skip_while(|a| *a != ARG).skip(1) {
        let done = match what.as_str() {
            "links" => take_links(),
            "archives" => set_archive_menu(true),
            "off" => give_back_links().and_then(|()| set_archive_menu(false)),
            _ => continue,
        };
        if let Err(e) = done {
            log::warn!("{ARG} {what}: {e}");
        }
    }
}

/// This Stroma's program file.
fn exe() -> Result<std::path::PathBuf> {
    std::env::current_exe().map_err(crate::error::io("finding Stroma's program file", "Stroma.exe"))
}

/// The command Windows runs for `path` with `args` before the file ("C:\...\Stroma.exe" --install "%1").
fn command(exe: &Path, args: &str) -> String {
    format!("\"{}\" {args}\"%1\"", exe.display())
}

/// The program a command starts (its first word, quoted or not).
fn program(command: &str) -> &str {
    let command = command.trim_start();
    match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or_default(),
        None => command.split(' ').next().unwrap_or_default(),
    }
}

/// A registry command with `link` for its `%1`: the program and its arguments (the link added when there is no `%1`).
fn filled<'a>(command: &'a str, link: &str) -> (&'a str, String) {
    let exe = program(command);
    let rest = command.trim_start();
    let rest = rest.strip_prefix('"').map_or(&rest[exe.len()..], |r| &r[exe.len() + 1..]);
    let args = if rest.contains("%1") { rest.replace("%1", link) } else { format!("{rest} \"{link}\"") };
    (exe, args.trim().to_owned())
}

/// Whether `command` starts the program `exe`.
fn starts(command: &str, exe: &Path) -> bool {
    program(command).eq_ignore_ascii_case(&exe.to_string_lossy())
}

#[cfg(windows)]
mod sys {
    use std::path::Path;

    use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    use winreg::RegKey;

    use super::{command, program, starts, Links};
    use crate::error::{io, Result};

    /// The `nxm` key, under the user's `Software\Classes`.
    const LINKS: &str = "nxm";
    /// The given-back program's command and icon, kept in Stroma's `nxm` key while Stroma has the links.
    const PREVIOUS_COMMAND: &str = "Stroma.PreviousCommand";
    const PREVIOUS_ICON: &str = "Stroma.PreviousIcon";
    /// The archive menu's verb under each archive's `shell` key.
    const VERB: &str = "Stroma.Install";

    /// `HKEY_CURRENT_USER\Software\Classes`, where both live (a test passes a scratch key instead).
    pub fn classes() -> RegKey {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(r"Software\Classes", KEY_READ | KEY_WRITE)
            .unwrap_or_else(|_| RegKey::predef(HKEY_CURRENT_USER))
    }

    fn open_command(key: &RegKey) -> Option<String> {
        key.open_subkey(r"shell\open\command").and_then(|k| k.get_value::<String, _>("")).ok()
    }

    /// The command Windows runs for a link: the user's own key first, else the machine's (Windows' merged view).
    fn links_command(classes: &RegKey) -> Option<String> {
        classes
            .open_subkey(LINKS)
            .ok()
            .and_then(|k| open_command(&k))
            .or_else(|| RegKey::predef(HKEY_CLASSES_ROOT).open_subkey(LINKS).ok().and_then(|k| open_command(&k)))
            .filter(|c| !program(c).is_empty())
    }

    /// Whether `program`, given with its whole path, was removed: what it left in the registry opens nothing. (One on a
    /// drive that isn't connected now is still somebody's.)
    fn is_gone(program: &str) -> bool {
        let path = Path::new(program);
        let drive = path.ancestors().last().unwrap_or(path);
        path.is_absolute() && drive.exists() && !path.exists()
    }

    pub fn links(classes: &RegKey) -> Links {
        let exe = std::env::current_exe().unwrap_or_default();
        match links_command(classes) {
            Some(command) if starts(&command, &exe) => Links { ours: true, other: None },
            Some(command) if is_gone(program(&command)) => Links { ours: false, other: None },
            Some(command) => Links {
                ours: false,
                other: Path::new(program(&command)).file_name().map(|n| n.to_string_lossy().into_owned()),
            },
            None => Links { ours: false, other: None },
        }
    }

    fn written(what: &'static str) -> impl FnOnce(std::io::Error) -> crate::error::Error {
        io(what, r"HKEY_CURRENT_USER\Software\Classes")
    }

    pub fn take_links(classes: &RegKey, exe: &Path) -> Result<()> {
        let (key, _) = classes.create_subkey(LINKS).map_err(written("writing the nxm key"))?;
        let mine = open_command(&key);
        if mine.as_deref().is_some_and(|c| starts(c, exe)) {
            return Ok(());
        }
        // (the user's own key's command is what goes back; one only the machine has comes back when the key goes)
        if let Some(previous) = mine {
            key.set_value(PREVIOUS_COMMAND, &previous).map_err(written("writing the nxm key"))?;
            let icon = key.open_subkey("DefaultIcon").and_then(|k| k.get_value::<String, _>(""));
            if let Ok(icon) = icon {
                key.set_value(PREVIOUS_ICON, &icon).map_err(written("writing the nxm key"))?;
            }
        }
        let set = || -> std::io::Result<()> {
            key.set_value("", &"URL:NXM Protocol")?;
            key.set_value("URL Protocol", &"")?;
            key.create_subkey("DefaultIcon")?.0.set_value("", &format!("\"{}\",0", exe.display()))?;
            key.create_subkey(r"shell\open\command")?.0.set_value("", &command(exe, ""))
        };
        set().map_err(written("writing the nxm key"))?;
        log::info!("Nexus Mods links open with Stroma now");
        Ok(())
    }

    pub fn give_back_links(classes: &RegKey, exe: &Path) -> Result<()> {
        let Ok(key) = classes.open_subkey_with_flags(LINKS, KEY_READ | KEY_WRITE) else { return Ok(()) };
        if !open_command(&key).is_some_and(|c| starts(&c, exe)) {
            return Ok(());
        }
        let Ok(previous) = key.get_value::<String, _>(PREVIOUS_COMMAND) else {
            drop(key);
            classes.delete_subkey_all(LINKS).map_err(written("removing the nxm key"))?;
            log::info!("Nexus Mods links no longer open with Stroma");
            return Ok(());
        };
        let set = || -> std::io::Result<()> {
            key.create_subkey(r"shell\open\command")?.0.set_value("", &previous)?;
            match key.get_value::<String, _>(PREVIOUS_ICON) {
                Ok(icon) => key.create_subkey("DefaultIcon")?.0.set_value("", &icon)?,
                Err(_) => key.delete_subkey_all("DefaultIcon")?,
            }
            let _ = key.delete_value(PREVIOUS_ICON);
            key.delete_value(PREVIOUS_COMMAND)
        };
        set().map_err(written("writing the nxm key"))?;
        log::info!("Nexus Mods links went back to {}", program(&previous));
        Ok(())
    }

    /// The command of the program Stroma took the links from: the one kept in Stroma's key, else the machine's own
    /// (still there under the user's key Stroma wrote); None when Stroma doesn't have them or nobody had them.
    pub fn previous_command(classes: &RegKey) -> Option<String> {
        let exe = std::env::current_exe().ok()?;
        let key = classes.open_subkey(LINKS).ok();
        if let Some(kept) = key.as_ref().and_then(|k| k.get_value::<String, _>(PREVIOUS_COMMAND).ok()) {
            return Some(kept);
        }
        let machine = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
            .open_subkey(format!(r"Software\Classes\{LINKS}"))
            .ok()
            .and_then(|k| open_command(&k));
        machine.filter(|c| !starts(c, &exe))
    }

    /// Starts `command` (a registry command, `%1` for the link) with `link`.
    pub fn start(command: &str, link: &str) -> std::io::Result<()> {
        use std::os::windows::process::CommandExt;
        let (exe, args) = super::filled(command, link);
        std::process::Command::new(exe).raw_arg(args).spawn().map(drop)
    }

    fn verb_key(ext: &str) -> String {
        format!(r"SystemFileAssociations\.{ext}\shell\{VERB}")
    }

    pub fn archive_menu(classes: &RegKey) -> bool {
        let exe = std::env::current_exe().unwrap_or_default();
        crate::library::install::ARCHIVES.iter().all(|ext| {
            let verb = classes.open_subkey(format!(r"{}\command", verb_key(ext)));
            verb.and_then(|k| k.get_value::<String, _>("")).is_ok_and(|c| starts(&c, &exe))
        })
    }

    pub fn set_archive_menu(classes: &RegKey, exe: &Path, on: bool) -> Result<()> {
        for ext in crate::library::install::ARCHIVES {
            let path = verb_key(ext);
            if on {
                let set = || -> std::io::Result<()> {
                    let (key, _) = classes.create_subkey(&path)?;
                    key.set_value("MUIVerb", &"Install with Stroma")?;
                    key.set_value("Icon", &format!("\"{}\",0", exe.display()))?;
                    key.create_subkey("command")?.0.set_value("", &command(exe, &format!("{} ", super::INSTALL_ARG)))
                };
                set().map_err(written("adding Install with Stroma"))?;
            } else if classes.open_subkey(&path).is_ok() {
                classes.delete_subkey_all(&path).map_err(written("removing Install with Stroma"))?;
            }
        }
        log::info!("Install with Stroma {} archives' menu", if on { "is in" } else { "left" });
        Ok(())
    }
}

#[cfg(not(windows))]
mod sys {
    use std::path::Path;

    use super::Links;
    use crate::error::Result;

    pub struct Classes;
    pub fn classes() -> Classes {
        Classes
    }
    pub fn links(_: &Classes) -> Links {
        Links { ours: false, other: None }
    }
    pub fn take_links(_: &Classes, _: &Path) -> Result<()> {
        Ok(())
    }
    pub fn give_back_links(_: &Classes, _: &Path) -> Result<()> {
        Ok(())
    }
    pub fn archive_menu(_: &Classes) -> bool {
        false
    }
    pub fn set_archive_menu(_: &Classes, _: &Path, _: bool) -> Result<()> {
        Ok(())
    }
    pub fn previous_command(_: &Classes) -> Option<String> {
        None
    }
    pub fn start(_: &str, _: &str) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::path::Path;

    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    use super::*;

    /// A scratch `Classes` key of the test's own, removed afterwards.
    struct Scratch(RegKey, String);
    impl Scratch {
        fn new(name: &str) -> Self {
            let path = format!(r"Software\StromaTest\{name}");
            let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(&path).expect("a scratch key");
            Self(key, path)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let user = RegKey::predef(HKEY_CURRENT_USER);
            let _ = user.delete_subkey_all(&self.1);
            let _ = user.delete_subkey(r"Software\StromaTest"); // (fails while another test's key is in it)
        }
    }

    fn links_command(classes: &RegKey) -> Option<String> {
        classes.open_subkey(r"nxm\shell\open\command").and_then(|k| k.get_value::<String, _>("")).ok()
    }

    #[test]
    fn only_other_games_links_are_passed_on() {
        let args = vec![
            "nxm://CrimsonDesert/mods/1/files/2?key=k".to_owned(),
            "--install".to_owned(),
            "nxm://skyrimspecialedition/mods/3/files/4".to_owned(),
        ];
        assert_eq!(link_domain(&args[0]), Some("CrimsonDesert"));
        assert_eq!(link_domain("nxm://"), None);
        assert_eq!(without_key(&args[0]), "nxm://CrimsonDesert/mods/1/files/2");
        let (passed, kept) = others(args, &["crimsondesert".into()]);
        assert_eq!(passed, ["nxm://skyrimspecialedition/mods/3/files/4"]);
        assert_eq!(kept, ["nxm://CrimsonDesert/mods/1/files/2?key=k", "--install"]);
    }

    #[test]
    fn commands_name_their_program() {
        assert_eq!(program(r#""C:\A B\x.exe" "%1""#), r"C:\A B\x.exe");
        assert_eq!(program(r"C:\x.exe %1"), r"C:\x.exe");
        assert!(starts(r#""c:\a\stroma.exe" "%1""#, Path::new(r"C:\A\Stroma.exe")));
        assert_eq!(
            filled(r#""D:\MO2\nxmhandler.exe" "%1""#, "nxm://a/b"),
            (r"D:\MO2\nxmhandler.exe", r#""nxm://a/b""#.into())
        );
        assert_eq!(filled(r"C:\V.exe -d", "nxm://a"), (r"C:\V.exe", r#"-d "nxm://a""#.into()));
        assert_eq!(command(Path::new(r"C:\S\Stroma.exe"), "--install "), r#""C:\S\Stroma.exe" --install "%1""#);
    }

    #[test]
    fn links_taken_from_another_program_go_back_to_it() {
        let scratch = Scratch::new("links-back");
        let classes = &scratch.0;
        let (other, _) = classes.create_subkey(r"nxm\shell\open\command").unwrap();
        other.set_value("", &r#""D:\MO2\nxmhandler.exe" "%1""#).unwrap();
        let stroma = Path::new(r"C:\Programs\Stroma\Stroma.exe");

        sys::take_links(classes, stroma).unwrap();
        assert_eq!(links_command(classes).unwrap(), r#""C:\Programs\Stroma\Stroma.exe" "%1""#);
        sys::take_links(classes, stroma).unwrap(); // (taking again keeps the one to give back)

        sys::give_back_links(classes, stroma).unwrap();
        assert_eq!(links_command(classes).unwrap(), r#""D:\MO2\nxmhandler.exe" "%1""#);
        assert!(classes.open_subkey("nxm").unwrap().get_value::<String, _>("Stroma.PreviousCommand").is_err());
    }

    #[test]
    fn a_removed_program_no_longer_has_the_links() {
        let scratch = Scratch::new("links-gone");
        let tmp = tempfile::tempdir().unwrap();
        let vortex = tmp.path().join("Vortex.exe");
        std::fs::write(&vortex, "").unwrap();
        let (key, _) = scratch.0.create_subkey(r"nxm\shell\open\command").unwrap();
        key.set_value("", &format!(r#""{}" -d "%1""#, vortex.display())).unwrap();
        assert_eq!(sys::links(&scratch.0), Links { ours: false, other: Some("Vortex.exe".into()) });
        std::fs::remove_file(&vortex).unwrap();
        assert_eq!(sys::links(&scratch.0), Links { ours: false, other: None });
    }

    #[test]
    fn links_nobody_had_leave_no_key_and_another_programs_stay() {
        let scratch = Scratch::new("links-none");
        let classes = &scratch.0;
        let stroma = Path::new(r"C:\Programs\Stroma\Stroma.exe");
        sys::take_links(classes, stroma).unwrap();
        sys::give_back_links(classes, stroma).unwrap();
        assert!(classes.open_subkey("nxm").is_err());

        sys::take_links(classes, stroma).unwrap();
        let (taken, _) = classes.create_subkey(r"nxm\shell\open\command").unwrap();
        taken.set_value("", &r#""C:\Vortex\Vortex.exe" -d "%1""#).unwrap();
        sys::give_back_links(classes, stroma).unwrap();
        assert_eq!(links_command(classes).unwrap(), r#""C:\Vortex\Vortex.exe" -d "%1""#);
    }

    #[test]
    fn the_archive_menu_comes_and_goes_for_each_archive() {
        let scratch = Scratch::new("archives");
        let classes = &scratch.0;
        let stroma = Path::new(r"C:\Programs\Stroma\Stroma.exe");
        sys::set_archive_menu(classes, stroma, true).unwrap();
        for ext in crate::library::install::ARCHIVES {
            let verb = classes.open_subkey(format!(r"SystemFileAssociations\.{ext}\shell\Stroma.Install")).unwrap();
            let command: String = verb.open_subkey("command").unwrap().get_value("").unwrap();
            assert_eq!(command, r#""C:\Programs\Stroma\Stroma.exe" --install "%1""#);
        }
        sys::set_archive_menu(classes, stroma, false).unwrap();
        assert!(classes.open_subkey(r"SystemFileAssociations\.zip\shell\Stroma.Install").is_err());
    }
}
