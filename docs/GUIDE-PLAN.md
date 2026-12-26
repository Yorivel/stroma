# The user guide: plan

For #73. The guide is `guide/`, shown by GitBook (`.gitbook.yaml`); this file is its plan and goes when the guide is written.

## How a page is written

- As the user's own guide for Dynamic Wardrobe does it: a one-line description, short friendly sentences, choices in tables,
  real examples folded away in `<details>`, tips in hints, and cards to the next pages at the end.
- For a player who has never seen Stroma. What to do comes first, how it works after it.
- One page for one thing a user wants to do. Buttons and menus by their exact names, in bold.
- Every step is read in the code or tried, never written from memory. What wasn't tried in the real app is listed below.
- What can go wrong is folded away at the end of a page: what is seen, and what to do.
- A feature and its page change in the same commit. Nothing is described before it is released.
- Pictures: `docs/GUIDE-MEDIA.md` lists each one. Five are still to be taken and left out of the pages until then.

## Pages

All of `guide/SUMMARY.md` is written, from the code of the version that brings the UX update, the import and Skyrim. None of it
has been followed step by step in the real app yet. Skyrim's page is written from `feat/skyrim`: check it again once that is merged.

## To check in the real app

For the agent on the user's PC. The pages were written from the code, without a running Stroma, so each step below has to be
followed once **as the page says it**, in the build that is going to be released (UX update and Skyrim merged).

- Only on throwaway setups: a test profile, test mods, a copied or spare game folder, a spare library. Never the user's own mods, saves
  or Mod Organizer 2 and Vortex setups. Where only the real thing would do, ask the user first.
- Where page and app differ, the page is corrected in the same commit; if the app is what's wrong, it goes into an issue or the log.
- Tick a line when it was seen working, and note what couldn't be tried and why. The pictures of `docs/GUIDE-MEDIA.md` can be
  taken on the way.

**Start here**

- [ ] `start/quick-setup.md`: from start to end on a clean Windows user. The installer's boxes, the sign-in, the card after the first
      check, the question about Mods Outside Stroma (does it come last?), the first launch.
- [ ] `start/coming-from.md`: the import from Mod Organizer 2 and from Vortex, cancelled halfway and done again; the offer when a game
      is added; Filter Mods > Needs Fixing after it. Are Mod Organizer 2's and Vortex's own words in the two tables right?
- [x] `start/how-it-works.md`: Game Output's row and its menu. Does the DLL come and go as `play/outside.md` says: Mods Outside
      Stroma on, off, Play Vanilla, the game removed?

**Mods**

- [ ] All pages of `mods/`: dragging an archive from Windows between two mods. Seen working: every button and menu name, Undo, Fix Files, the
      mod window's tabs and letters.

**Nexus Mods**

- [ ] `nexus/downloads.md`: the account menu, pause and resume on the notification, Resume Paused Downloads and the folder commands in the
      view's menu. Free and Premium, as far as the account allows.
- [ ] `nexus/browse.md`: Show Hidden Mods, Track and Endorse from all three places (those change the user's account: ask first). Seen
      working: Show, Filter and Sort, Hide from Browser.
- [ ] `nexus/collections.md`: the website's button for mod managers opens the collection in Stroma (not confirmed), a newer revision (none
      came along). Seen working: New Profile, optional mods, Cancel, Continue, Finish Without the Rest.

**Play**

- [x] `play/launch.md`: Launch on Home and above the list, Unlock, Don't Lock Again, Stop Waiting, Play Vanilla. With a stand-in game.
- [ ] `play/outside.md`: a start from Steam, the notice and its buttons, a start after a game update (if one comes along). Seen
      working with a stand-in game: a start outside Stroma, Stroma open and closed, and its notice.
- [ ] `play/profiles.md`: that Steam Cloud leaves a profile's own saves alone (read in the code only). Seen working: Own Saves on (empty,
      the kept ones) and off (kept aside, deleted), Own Settings (copied, kept aside), Copy Saves To another profile.
- [x] `play/game-update.md`: the "Was Updated" card. With a stand-in game and a made-up update; no real one came.
- [x] `play/tools.md`: Mark as Tool, Add Tool, a tool with the mods, one with Sees the Mods off beside the running game, a file written into the
      output mod.

**The guide in Stroma**

- [x] Help > Guide, Help > Search Guide..., a guide row of the Command Palette open the right page, with its pictures. (Learn More: seen,
      not pressed.)
- [x] A first start (a fresh user data folder): Get Started, each tick when its step really happened. The welcome: its picture only.

**One release with everything** (the user's decision, 2026-12-25: UX, Skyrim and this branch together; #93)

`claude/kind-hopper-9t1a1w` has `feat/skyrim` as of `6cb8361` merged in, the conflicts resolved. The main agent tests it on the user's PC
and does the push to `main`; the user gives the final OK.

- [x] Commits on `feat/skyrim` after `6cb8361`: there are none.
- [x] The conflicts were in `commands/launch.rs` (Play Anyway beside the mods' own loader), `commands/mod_list.rs`, `library/install.rs`
      and `lib.rs`: read that merge once.
- [ ] Skyrim through SKSE once more, its folder not as Steam installed it: Play Anyway, then the loader starts it.
- [x] Move a plugin in the Plugins view: the profile's tab gets the dot; Ctrl+S; Don't Save brings the order back.
- [x] LOOT changes the plugin list: taken over, with the dot (saved at once when the profile has no tab open), and Undo works.
- [x] Updating a copy of a 0.50.0 setup again, as in #93: this branch adds files to the library.
- [x] Importing a Skyrim setup from Mod Organizer 2 and one from Vortex: the Plugins view has the same order, and the same ones on, for
      each profile. For Vortex, also for a profile that isn't in use, and after its Purge Mods.
- [x] REDmods are loaded (`games/cyberpunk-2077/frameworks.md`; #95).

**Skyrim from Steam** (`steam_start.rs`, `steam_options.rs`; nothing of it has met the real Steam yet)

- [ ] The plug on Skyrim, Set Up in Steam: Steam closes and comes back by itself, signed in, with the line in Skyrim's Launch Options and
      every other game's as it was. Do It by Hand: the line is copied, and `steam://gameproperties/489830` opens its properties.
- [ ] Play in Steam with Stroma closed, then with Stroma open: Stroma comes up and launches the main profile, through SKSE. Bethesda's
      launcher doesn't show.
- [ ] Steam while it runs: "running", the overlay, the playing time, Steam Cloud. After the game: Play again works, and Steam doesn't count
      Stroma's window as the game.
- [ ] Play Vanilla from Stroma with the line in: no mods, Bethesda's launcher. The next Play in Steam has the mods again.
- [ ] The plug off with the line in: no mods. A desktop shortcut made by Steam: as Play.
- [ ] Skyrim restarting itself through Steam (after an update, say) doesn't go round in a circle.
- [ ] Uninstalling (test copy): it offers to take Stroma out of Steam, and does.

**The game guides** (`guide/games/`, the user's decision: the general pages are for every game and only use games as examples; what is
one game's own is in that game's guide, each built the same: At a Glance, Your First Mod, its own pages, its problems and known issues)

- [ ] Each game: do its "Your First Mod" step by step as a new user, and compare "At a Glance" with the app.
- [ ] Skyrim: the menu texts of a marked plugin and of Load ... After, LOOT's take-over, the tools Add Tool... finds.
- [x] Cyberpunk 2077: the example in Who Wins in Archives. A REDmod installs like any other and is loaded (#95).

**Saving a mod list**

- [x] Move a mod: the dot; Ctrl+S: gone. Move it, close the tab: Save, Don't Save and Cancel each do what they say, and so does closing
      Stroma.
- [x] With unsaved changes: start the game outside Stroma (Mods Outside Stroma on; a stand-in game) and see the saved list; Launch Profile saves and plays the
      new one, and the dot goes.
- [x] With unsaved changes: install, rename and delete a mod, then Don't Save. The list is as before, those three stay done.
- [x] End Stroma in the Task Manager with unsaved changes: they are back at the next start, with the dot.

**Your games**

- [ ] `games/crimson-desert`: an ASI plugin in the game without a loader. Seen working: where it goes, two JSON mods on one file (a test).
      Corrected: loose JSON files that are alternatives aren't asked about (#96).
- [ ] `games/cyberpunk-2077`: the launcher and the first screen are skipped. Seen working: the winner inside archives (a conflict rule since #89).
- [x] `games/the-witcher`: a mod of loose files lands in `Data\Override`; no Own Settings in its profiles' menus.
- [ ] `games/skyrim.md`: written from `feat/skyrim`, read it again after the merge. SKSE as a mod, the fixes in a plugin's menu, LOOT
      with Undo, a second drive's tools offered by Add Tool.

**Your setup, When it's wrong**

- [ ] `setup/storage.md`: a drive taken out and back, a library opened by its file. Seen working: a backup, the list of backups, a game
      removed and brought back from its backup without a difference.
- [x] `setup/window.md`, `setup/settings.md`: every shortcut and every setting by its name on the page.
- [ ] `setup/update-uninstall.md`: the uninstaller's question and its three answers, on the clean Windows user only.
- [ ] `help/`: About's Copy. Seen: the log's folder, Show in Game Log, no sign-in in the log.

**The Nexus Mods page**

- [ ] Every line of `docs/nexus-page.bbcode`, as the section below says.

## For the user

- A GitBook space connected to this repository (Git Sync, branch `main`), once the guide is merged.
- Until Nexus Mods gives Stroma its own sign-in (#32), Quick Setup explains the API key; it changes with that.
- The guide is built into Stroma too (Help > Guide), pictures included: the placeholders have to be replaced **before** a release, and
  GIFs kept small, as they make the download bigger. `src/lib/guide.test.ts` fails when a link or a picture leads nowhere, or a page uses
  Markdown Stroma can't show. GitBook doesn't have to be public for it.
- Known Issues (`guide/help/known-issues.md`): a fixed one goes out in the commit that fixes it. The warning about 0.50.0 stays while people may still have it.

## The Nexus Mods page

`docs/nexus-page.bbcode` is its new text, for the release that brings the UX update and Skyrim. It uses the pictures of
`docs/GUIDE-MEDIA.md`. **Not before that release, and only at the user's word:** the page loads its pictures from the
`nexus` branch, so what is pushed there is public at once.

1. Take the pictures, and check every line of the text against the released build. Once the guide is public, add its link at the top.
2. On the `nexus` branch: the text into `description.bbcode`, The Witcher and Skyrim into `summary.txt`, the pictures into
   `media/`, the numbered old ones out only after the new text is on the page.
3. `publish.py`, then look at the page.
