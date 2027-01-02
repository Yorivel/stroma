//! Help > Report a Problem... (#69, `crate::report`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::plugin_list::plugins_told;
use super::*;
use crate::report::{self, Hidden, Part};

/// What a report would hold, and which reading it is of.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// Each reading has its own: what is packed is what the user has seen ([`save_problem_report`]).
    number: u32,
    parts: Vec<Part>,
}

/// The reading that was begun last of those that are done, and the `.zip` made of it.
struct Shown {
    report: Report,
    pack: Option<PathBuf>,
}
static SHOWN: Mutex<Shown> = Mutex::new(Shown { report: Report { number: 0, parts: Vec::new() }, pack: None });
/// How many readings were begun.
static BEGUN: AtomicU32 = AtomicU32::new(0);

impl Shown {
    /// Keeps `report`, unless it was begun before the one that is there (a large game's takes longer than the next).
    fn take(&mut self, report: &Report) {
        if report.number > self.report.number {
            *self = Self { report: report.clone(), pack: None };
        }
    }

    /// The parts `ids` of the reading `number`.
    fn chosen(&self, number: u32, ids: &[String]) -> std::result::Result<Vec<Part>, &'static str> {
        if number != self.report.number {
            return Err("The report was read again meanwhile. Look through it once more, then pack it.");
        }
        let is_in = |part: &&Part| ids.iter().any(|id| id == part.id);
        let chosen: Vec<Part> = self.report.parts.iter().filter(is_in).cloned().collect();
        if chosen.is_empty() {
            return Err("Nothing is chosen for the report.");
        }
        Ok(chosen)
    }
}

fn last_shown() -> MutexGuard<'static, Shown> {
    SHOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a report would hold, about `game` when it is about one: each text as it would be packed.
#[tauri::command]
pub async fn problem_report(
    app: tauri::AppHandle,
    state: State<'_>,
    nexus: NexusState<'_>,
    game: Option<String>,
) -> Answer<Report> {
    let number = BEGUN.fetch_add(1, Ordering::Relaxed) + 1;
    let data = answer(state.user_data())?.clone();
    let managed = game.map(|game| ManagedGame::open(&data, &game)).transpose();
    let managed = answer(managed)?;
    let steam = managed.as_ref().and_then(|managed| installed(&state, managed, false).ok());
    let settings = state.settings().clone();
    let account = nexus.view().account.map(|account| account.name);
    let version = app.package_info().version.to_string();
    let parts = tauri::async_runtime::spawn_blocking(move || {
        log::logger().flush();
        let hidden = hidden(&data, managed.as_ref().zip(steam.as_ref()), account.as_deref());
        let mut parts = gather(&data, managed.as_ref(), steam.as_ref(), &settings, &version);
        for part in &mut parts {
            part.text = hidden.hide(&part.text);
        }
        parts
    });
    let parts = parts.await.map_err(|e| e.to_string())?;
    let report = Report { number, parts };
    last_shown().take(&report);
    Ok(report)
}

fn gather(
    data: &UserData,
    managed: Option<&ManagedGame>,
    steam: Option<&SteamApp>,
    settings: &Settings,
    version: &str,
) -> Vec<Part> {
    let webview = tauri::webview_version().ok();
    let mut setup = report::of_stroma(version, webview.as_deref(), settings);
    let order = managed.map(|managed| (managed, managed.setup.saved_load_order(managed.profile())));
    if let Some((managed, order)) = &order {
        let about = match order {
            Ok(order) => report::of_game(managed, steam, order),
            Err(e) => format!("\nGame: {}\nIts mod list can't be read: {e}\n", managed.name),
        };
        setup.push_str(&about);
    }
    let mut parts = vec![
        Part::new("setup", "Setup.txt", Ok(setup)),
        Part::new("log", "Stroma.log", report::end_of(&data.logs().join(crate::logging::FILE))),
    ];
    if let Some((managed, order)) = order {
        let plugins =
            steam.zip(order.as_ref().ok()).and_then(|(steam, order)| plugins_told(managed, order, &steam.folder));
        parts.push(Part::new("mods", "Mod list.txt", order.map(|order| report::mod_list(managed, &order))));
        parts.extend(plugins.map(|text| Part::new("plugins", "Plugins.txt", text)));
        parts.extend(report::game_log(managed).map(|text| Part::new("game-log", "Game log.txt", text)));
        parts.extend(report::crash_log(managed).map(|text| Part::new("crash", "Crash log.txt", text)));
    }
    parts
}

/// The folders and names of this PC that no report says.
fn hidden(data: &UserData, game: Option<(&ManagedGame, &SteamApp)>, account: Option<&str>) -> Hidden {
    use crate::desktop::known_folder;
    let mut hidden = Hidden::default();
    hidden.folder(&data.dir, "<Stroma's data>");
    // (several libraries look alike in a report: each has its number)
    for (i, library) in crate::libraries::available(data).iter().enumerate() {
        hidden.folder(&library.dir, &if i == 0 { "<library>".to_owned() } else { format!("<library {}>", i + 1) });
    }
    if let Some((managed, steam)) = game {
        hidden.folder(&steam.folder, "<game>");
        hidden.folder(&managed.downloads_dir(data).0, "<downloads>");
    }
    for known in ["%LOCALAPPDATA%", "%APPDATA%", "%SAVEDGAMES%", "%PROGRAMFILES%"] {
        hidden.folder(&known_folder(known).unwrap_or_default(), known);
    }
    hidden.folder(&known_folder("%DOCUMENTS%").unwrap_or_default().join("My Games"), r"%DOCUMENTS%\My Games");
    if let Some(windows) = std::env::var_os("WINDIR") {
        hidden.folder(windows.as_ref(), "%WINDIR%");
    }
    let profile = known_folder("%USERPROFILE%").and_then(|dir| Some(dir.file_name()?.to_string_lossy().into_owned()));
    for name in profile.into_iter().chain(std::env::var("USERNAME")) {
        hidden.name(&name, "<user>");
    }
    hidden.name(&std::env::var("COMPUTERNAME").unwrap_or_default(), "<PC>");
    hidden.name(account.unwrap_or_default(), "<Nexus Mods account>");
    hidden
}

/// Packs the parts `ids` of the reading `number`, the one that shows, into the user's Downloads folder. Answers with the file's name.
#[tauri::command]
pub async fn save_problem_report(number: u32, ids: Vec<String>) -> Answer<String> {
    let parts = last_shown().chosen(number, &ids)?;
    let chosen: Vec<&Part> = parts.iter().collect();
    let Some(folder) = crate::desktop::known_folder("%DOWNLOADS%") else {
        return Err("Windows doesn't say where your Downloads folder is.".into());
    };
    let path = answer(report::pack(&chosen, &folder))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    log::info!("report packed: {} parts", chosen.len());
    last_shown().pack = Some(path);
    Ok(name)
}

/// Shows the last one packed in File Explorer.
#[tauri::command]
pub async fn reveal_problem_report() -> Answer<()> {
    let pack = last_shown().pack.clone();
    reveal_in_windows(pack.ok_or("There is no report yet.")?).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_packed_is_what_shows() {
        let of = |number, text: &str| Report { number, parts: vec![Part::new("setup", "Setup.txt", Ok(text.into()))] };
        let mut shown = Shown { report: of(0, ""), pack: None };
        let ids = ["setup".to_owned()];
        // (the second was asked for later, and is done first)
        shown.take(&of(2, "no game"));
        shown.take(&of(1, "a game"));
        assert_eq!(shown.chosen(2, &ids).expect("(shows)")[0].text, "no game");
        assert!(shown.chosen(1, &ids).is_err(), "not what shows any more");
        assert!(shown.chosen(2, &[]).is_err());
    }
}
