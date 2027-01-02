# Development log

Where the work is, so that it can be picked up without looking back. Newest first; "Where things stand" is rewritten each time.
What users get is in `CHANGELOG.md`, the plan and decisions waiting for the user are the GitHub issues. Everybody can read this file: nothing about anybody's own PC
or mod lists, private paths or unreleased matters of others in it.

## Where things stand (2027-01-02)

- **0.66.0 is released** (tag v0.66.0, f7af3f8d), the first one GitHub built. TESTED with the release's own files, hidden: the update from 0.65.0 with nothing lost, The Witcher 3 with 19 mods, Skyrim with 1,055 plugins, Pandora, BodySlide, TexGen and DynDOLOD with their marks and running them again. The published setup is the file GitHub attested. NOT tried: running that `StromaSetup.exe` (its script is 0.65.0's), Cyberpunk 2077 and Crimson Desert with the release's own file (both ran the same day with the same VFS in another build). **#149 is built** and tried with a real Vortex (its mods out of the game's folder, below). **In hand in the app's session:** #132: Move to Library... and the import's Move with Move Back are on `main` (below; three reviews' 43 points fixed). Try Out with shared files (step 5) is on `main` too, its two reviews' points fixed. **Step 6:** 120,000 small files and one mod of 12 GB are done (below). **The review of all of #132 is done** (12-30, 11 points, all fixed; below). The drives that get full or are pulled out are tested too, on a virtual one (12-30, below): #132 is done but for what that part names as not tried. **#141 (themes of one's own):** built, tried in the real program and on `main` (below). **#145 (the wrong file offered as an update)** is built and tried (below); #146, grouping the files of a page, can build on it: its part about merged mods is fixed (below), the plan for the rest has the user's OK, as step 2 of the mod list's new look (#157), whose step 1 is built (below).
- **App's session, now:** all four steps of #157 are built and on `main` (below), and #161, what Clean Up says and asks. #147 (locked lists, steps 1 and 2), #164 (menus for several
  selected items) and #167 (hide mods that are off) are built and tried live (below). #166 (compare two profiles) is done in all three steps (below).
  Step 3, a copy of a collection's list (the rest of #147), is built in all four parts (below). **In hand:** #165 (split view), agreed by the user on 01-02 in its four steps. All four steps are done (below), the issue is closed. The review of what is new since 0.66.0 is done (below). #69 (Report a Problem...) is built (below). #118 (sharing a mod list) is on hold by the user since 12-28. **#80 (ReShade) is done** (below). **#175 (Play Without Mods looks at the folder first) is done** (below), and so are #177, #178 and #142. The review of all that is done, its nine points fixed (below). **#36, #127, #129, #132, #141 and #145 are closed** (below). **Nothing agreed is left here that doesn't wait** for the user (#133 and #125: a real sign-in and download; #118, #156, #171, #173, #174), for Nexus Mods (#10, #32) or for a CurseForge key (#115). **Next: 0.67.0,** the user's yes of 01-02. In this order: (1) the games session's review of its part since 0.66.0, and Skyrim, Cyberpunk 2077, Hogwarts Legacy and Crimson Desert with today's VFS; the guide inside Stroma (#148, docs session); (2) nothing in `src` and `src-tauri` changes any more, a release build for pictures and measuring; (3) `docs-pass`: guide, README, Nexus page and pictures (docs session), the games' pages (games session), the changelog (app's session, done: every change a user sees has its line); (4) version, tag, GitHub's build, the update from 0.66.0 and the games with those files, publishing. A tab in a window of its own is an issue for the user to decide. #154 is built (below). So is #156's web view that ends; its last point, a notice when Stroma runs as administrator, is built, but not seen yet: that needs Windows' question to be answered. Of #125 only parts that need the user are left: a real sign-in with a download after it, and Stroma started by a link. A web view that ends while work runs is done too (#156, below).
- **Docs (a session of their own, branch `docs/vfs-current`, everything pushed):** the pass over the README, the guide and the developer pages is done (below). **Nothing agreed is left that doesn't wait for the user or the release.** **Waits for the user:** (1) the guide inside Stroma (#148): the plan is in the issue, with a trial to click through on the local branch `guide/in-app`, which isn't for main; (2) the website, done together with them: three ideas are drawn, which one? The interface doesn't belong whole into the page, and the bright blue look doesn't click; (3) where people read the guide on the web (#73): on GitHub its GitBook tags show as text; (4) the card for shared links, `testing/readme-art/social-preview.png`: only they can upload it (the repository's Settings, General, Social preview). **With the release:** the pictures once more with its build (two commands; the interface is settled since 01-02, so only #148 or #171 would change them); the README's games, covers and text get The Witcher 2 ("Six games" stands in two places) and what else is new; `docs/PERFORMANCE.md` and the Nexus page's numbers measured again. **At the end** one pass over all of them together: links, names and looks.
- **The Witcher 3's script merges** (unreleased, below) are done, on `main` and tried in the game. Nothing of it is left open; the games session has the plugin from here.
- **The Witcher 2 as a game (#169):** its plugin, its pages in the guide, mods made for the player's documents and the order of packed files are built and tried in the game (below). **Waits for the user:** #180, the plan for editing the game's own scripts in Stroma. #172 and #179 are done (below).
- **Games and tests, now (01-02, evening):** in hand for 0.67.0. The review of the games' part since 0.66.0 is done, its six points are fixed (below). **Next:** a release build with them in Crimson Desert, The Witcher 2 and The Witcher 3; then, once GitHub has built 0.67.0, all games with its own files.
  **Waits for the user:** whether the second part of #153 is dropped (recommended), and a small group of testers with other PCs (#174). **NOT tried:** the window of #160's message while a game runs, hours of sleep, hibernation.
- **Games and tests (#135):** released with 0.66.0: the outdated sign, Skyrim 1.5.97 and the search for the faulty mod (#116), better merges and messages for The Witcher 3 (#123), its loose settings and menus (#124), the folder DLL of another Stroma, saves that remember their mods, and copies of them before a start with other mods (#128). The rehearsal of a Crimson Desert update is done (#110). Marks for mods whose packed files an update changed (#139, done), faster folder listings (#137) and one copy for all who write a file (#136) are on `main` too. An hour with Skyrim and 30 starts without Stroma's window (#126) went well; Cyberpunk 2077's saves are read too (#128). The Witcher 3's saves in the view are tried, and Skyrim's start is timed (#137, done). **#116's run after a change is done** (all four tools, below). **The tour through Skyrim** runs in Stroma and in Mod Organizer 2 (below); its speeds aren't settled, that needs an idle PC. **A small Wabbajack list is imported whole and played** (#63, below). **A large one too:** Nordic Souls, 1,359 mods, is imported and plays through Stroma as in its own Mod Organizer 2 (below). **The tour through The Witcher 3** runs (`tools/live/tour_witcher.py`, below). **In hand:** #150, what takes the time before a large list's game starts: first each step's time in the log. **Then, in this order:** the rest of #126 (Play in Steam itself, sleep, a full drive for real) and of #128 (Hogwarts Legacy's and Crimson Desert's saves; worn or stored items, a quest, another version, another order); then 0.66.0's own files with Skyrim, one of its tools and The Witcher 3, once they are there.
- **Crimson Desert** (#126, unreleased, below): the tour runs whole without mods, with a real list and with 28 mods, and for an hour with those. It led to a better merge of XML lists. Found besides: #152.
- **Fast flights, a full drive, #151** (#126, below): flights done in Skyrim, Cyberpunk 2077, The Witcher 3 and Hogwarts Legacy; a full drive done, five faults fixed; #151 tried in the game. The hours of play are done in all games: whole in The Witcher 3, Hogwarts Legacy and Crimson Desert; Cyberpunk 2077 ends early after many loads, without Stroma too (below). **#126 is done:** sleep and wake went well too (12-31, below). The Witcher 3 crashes while loading without Stroma too (12-31, below). **#128 is done** for all five games (`docs/SAVES.md`; below).
- **Hogwarts Legacy** (#114, unreleased): a profile's own saves work again after the game changed its folder. A new character plays and saves there. Not tried: walking about.
- **#150 is done** (unreleased, below): the starts with nothing in memory are timed, and `docs/VFS.md` says why each launch still reads all mods.
- The test setup for Skyrim (`testing/data/skytools`) has all its mods on again. Two of the tests' own, Stroma Save Lab and Stroma Lab Things, are off on purpose.
- **The app's session (branch `app`, #135):** released with 0.66.0: #134, #108, #119, the release workflow (#27), the repo pass (#120), the question cards (#109) and #129 (names, menus, lists on cards, names typed in place). #138 (no window from Windows) and a Mod view that failed at its files are fixed. **#130 is built (the user's OK of 12-29):** the mod's page beside the list, a conflict that marks its two mods, one page for download and mod, collections, how files open and Game Output's page are done and tried live. Its times in a release build are fine and the guide has new pictures: closed. **#131 is built (the user's OK of 12-29):** settings by plain names with a tab for the open game, a color per game, a search that leads on, the account and gear menus; tried live, closed. Next: #125 (done of it: a download asked for in Stroma installs by itself; tested in the code only, a real one from Nexus Mods is still to be tried), **#143 is built** (one notification for several downloads and installs, the user's OK of 12-29; tried live with made-up downloads); then the first start (#125; done of it besides: the line that the lower mod wins, the empty list with **Get your first mod**, the sign-in at the first download, and **Ready to play** under the first mods; all four tried live and hidden on test data, signed out only for the interface, with every account and download command held back. NOT tried: a real sign-in with the download after it, the wait for Nexus's own sign-in page, Play from there up to the game. Then the first start's card (setups to bring over, games as covers, the copy) and adding a game without questions; tried live and hidden with made-up setups, games, room and copies. A Mod Organizer 2 setup (made up, 3,004 files) brought over through the card by the real core: stopped halfway, gone on with, every file the same, order and separators right, the source untouched; and a game added by its cover, with mods on outside Stroma. Found there and fixed: the empty Default stayed the main profile, so a start from Steam had no mods. A **Mod Manager Download** clicked before its game is in Stroma waits for the game now; until then it closed Stroma without a word. Tried live with links handed to the page and a made-up download. NOT tried: a Vortex setup through the card, a real game played after it, Stroma really started by such a link (this PC has another program that would get it). Offline (tried live): a quiet start, the Nexus Mods tab and a download say why, with Try Again and Retry; the collections view offline isn't tried. A test Stroma with truly new user data finds the PC's own libraries: checks mark theirs as used before (`onboarding_bg`, `measure.py`). Failed downloads and installs keep a row in the list (`failures.svelte.ts`) and Set Up in Steam is offered once after a game was played: both tried live with made-up answers. A collection says how many files a free account downloads by hand: tested in the code only. Left: the rest of the issue's "To test") and #132. A theme designer (#141) is agreed for after 0.66.0: one theme for all games, and groups by part of the window, so shared colors are split first; the note beside the folder DLL named after it (#142) can wait. **Decided by the user:** once Stroma is officially out on Nexus Mods, each release's finished files get a Defender scan before they are published (a step in `docs/RULES.md`; tried on 0.65.0's files, clean), and releases come less often. Not before that. For the user: the glib alert (only in Tauri's Linux part, not in the Windows build). It makes the releases from 0.66.0 on; the first built by GitHub is to be watched step by step (`docs/RULES.md`, Releasing). **#144 is built** (one row and one page per mod, the user's OK of 12-29) and tried live and hidden with a made-up mod of three files on test data: the row, Install... and its card by keyboard, Escape, the page before and after an install with the scroll place kept, Install Other File, Reinstall under the gear, Ctrl+F, a download without a page, Go Back. The try found and fixed: the version of an extra shown for the mod, the place lost at each re-reading of the lists, a loading bar without end. Six parity checks looked for the mod list by a class it no longer has: corrected; `contextmenus_bg`, `sidebar_bg` and `find_bg` ran, the other four (`checkboxes`, `drag`, `modlist`, `scrollbars`) not since. NOT tried: a real install from the page, dragging such a row, a screen reader. Known: deleting an installed mod while its page shows leaves "Select a mod"; Enter on a row whose page already follows the selection isn't a step of its own for Go Back (since #130). Next: what is left of #125's "To test" (a real sign-in with a download after it needs the user). **#132's plan is approved (the user, 12-29), after 0.66.0**; it also names a gap in Move to Library... to another drive, whose fix may go into 0.66.0 if it is done by then. Downloads gets no section for tracked mods (the user, 12-29). **#121 is built** (below). **#133:** a finished backup is read again before it counts (tested in the code only); the plan for Lite is approved (the user, 12-29), with one rule: a file that can't be found stops the restore before it starts, unless the user gives the file or restores anyway, knowing what will be missing. **Lite backups are built** (below), reviewed and tried live; a real download into a restore is still to be tried. **#127 is built** (below). Then release 0.66.0. #149 is new: Stroma takes Vortex's mods out of the game's folder itself; it comes right after 0.66.0, before #132 (the user, 12-29).
- **#116, Skyrim:** parts 1, 2 and 4 are done. Hard links in the import: only as a way to try Stroma out, said to be temporary (decided by the user on 12-29, plan in #132). Part 3: LOOT, Pandora, BodySlide, TexGen, DynDOLOD, SSEEdit's cleaning, Wrye Bash and Nemesis run whole through Stroma. NOT tried: Synthesis with patchers (its window stays black hidden), ENB (running it accepts its licence, which is the user's to do) and xLODGen (not on Nexus Mods), Skyrim 1.6.1170 (Steam no longer gives out its program), a long session with the tools' output, a long-used real setup, a free Nexus Mods account. Left of parts 5 and 6: Skyrim's part of the troubleshooting pack (#69), groups in the Plugins view. **Decided by the user:** Stroma doesn't show conflicts per record, that is for xEdit (#140).
- **Decided by the user:** mods made for DMM have to work, but Stroma goes its own way in how; DMM is no model to follow. #63 (Wabbajack): Wabbajack installs a list, Stroma imports it; nothing to ask first.
- Of the gaps against DMM (#111, `docs/CRIMSON-DESERT-FORMATS.md`) only changes to single fields of `.paac`, `.paatt` and `.pamhc` are open.
- #44's rest needs the real screen; #10 waits for Nexus Mods. #45 is closed: no view of a session's changes (the user, 12-31).
- **#44, still to be seen on the real screen:** what Stroma shows while the game loads, the notice at a start from Steam, Play Vanilla, the question after a game update.
- **Decided by the user:** Stroma leaves Steam's overlay alone: #82 and #105 are closed.
- **Nexus Mods (#32):** asked again on 12-27: the API key during the review, the Nexus Mods tab's full scan, the daily check. No answer yet. The daily scan is gone since (#108).
- **Waits for the user:** the issues with `needs-user` (#44 and #156: things to see on the real screen; #10: Nexus Mods' answer); publishing the Nexus page (still a draft); a GitBook space on `main`; five pictures that need the real
  screen (`docs/GUIDE-MEDIA.md`).

## 2027-01-02, the review of the games' part since 0.66.0

Six points, all fixed; none of them was ever in a release. Each has a test.

- The Witcher 2: a rule (**Always Win Over...**) didn't count for scripts that lie unpacked or in some packages. A readme beside the versions of a user package stopped its merge. Script sources beside a user package with scripts were put into the game's folder. A mod whose package is named to come after the game's patch (`_my_mod.dzip`) lost its place behind it.
- The Witcher 3: that a mod has the same script twice was told only where Stroma merges everything itself, not where it adds to a finished merge.
- Crimson Desert: a mod that adds a second entry of a name to a list changed what the other entries are known by, so another mod's change to the first could be lost. The game's list decides that now, for the merge and for **Conflicts** alike.
- The guide's pages about the games, `docs/VFS.md`, `docs/SAVES.md` and the changelog were compared with it: one sentence added, on packages named after the patch.

## 2027-01-02, the docs pass: README, guide, developer pages, pictures

- README: one look with the Nexus Mods page, with a film of its own (the logo opens into your game, your mods and what you play), only what 0.66.0 has, the covers alone in place of the boxed cards. Its seven pictures are its own (`assets/app`), taken with 0.66.0, so that it shows what people download.
- Guide: its twenty pictures show the real Stroma with real Skyrim mods, each taken by a script (`docs/GUIDE-MEDIA.md`), and its last made-up examples are real mods. New in it: an installer with choices, the list's views, two profiles compared, split view, the theme designer, ReShade's tab, The Witcher 2's pages. `guide.test.ts` compares its names and its shortcuts with the program's.
- Developer pages: what #168 listed, with a test that the live tests' page names every one; the bug form. The next version's notes start with `### Highlights`, which is a step of the release now.
- CI no longer stops a run on `main`: the README's badge called that "failing". Found on the way: a test that fails now and then on GitHub (#179).
- The six issues closed in the evening were looked up on all pages: only an open question in `docs/VFS.md` was out of date (#36).
- TESTED: ReShade and three presets got and installed as the guide says; the guide's pictures and films looked at inside Stroma; all 258 outside links of the public pages answer; `page_pictures.py`, rewritten for the same library (its five pictures are right, the approved ones stay until the release). NOT run since `tools/live/live.py` waits up to 90 s for a slow start: `gameupdate.py`, `listimport.py`, `savelab_cyberpunk.py`.

## 2027-01-02, the last open points of #127, #129, #132, #141 and #145

- Saves copied to the game (#127): a copy that breaks off in the middle of a save leaves nothing of it, and the next try brings each save once. A test in the code, with a file that can't be read; a drive that really is full goes the same way (`Stroma.adding`, CODE-INSPECTED).
- Possible updates (#145): TESTED hidden with made-up updates and the download held back: for a mod on Auto Update, **It's an Update** fetches the file by itself, once; **It's a Different File** doesn't.
- The five issues are closed. What only a person at the PC can see is listed in #174: a screen reader, Windows' color picker. NOT tried, and no issue of its own: a power cut or a USB drive pulled out while mods are moved (#132; the process was killed 51 times and a virtual drive pulled out instead), Steam Cloud after saves were copied (#127), a real pair of files Nexus Mods doesn't link (#145).

## 2027-01-02, a card open while a game starts (#129)

- Fixed: the lock for a running game came up under an open dialog, but had the keyboard, so Enter could press an Unlock nobody saw. A card over the whole window (`OnboardingCard`) now puts the dialogs that are open below it (`coverDialogs`, `lib/focus.ts`) and brings them back as they were; one that opens later lies over it, as before.
- TESTED hidden, with a made-up run: a list with ticks while the game starts, runs and ends, with the lock on and off; closing the window then (the question about unsaved lists comes over the card). That a running game refuses the deletion itself is the core's (`change_files`), read in the code.

## 2027-01-02, all the hooks or none (#172), and a test that failed now and then (#179)

- **#172:** a hook the virtual folder needs that doesn't go in takes the others out again; the game runs without mods and the log says which one and why (`vfs-hook/src/hooks.rs`). `began` is written once all are in, and a detour does nothing before. Hooks for starting programs and for asking a file's full path may be missing: the mods' files are there, and the log says what isn't.
- TESTED: the real DLL, 64-bit and 32-bit, loaded into a program in which one of ntdll's functions can't be hooked (a needed one, one only newer versions of Windows have, one it can do without), and the same program without that. The release build in two games: The Witcher 3's tour, whole and hidden, and The Witcher 2 (32-bit) in play with two HUD mods; folders and saves as before. NOT tried: a real security program, hooks that are made but can't be switched on, an older Windows.
- **#179:** who waits for the mods second (`index_is_current`) waits too, also when the first has taken the work already; a test shows it, and fails without the change. The test that failed on GitHub renames its folder as Stroma does, which waits for a virus scanner. Whether that was the cause shows only on GitHub, over time.

## 2027-01-02, the review of ReShade, the report and Play Without Mods

- Nine points, all fixed. The report: what is packed is the reading that shows, also when an older one ends later; a folder with a dot in its name (`Jane Doe v1.2`) is no file, so it isn't named. ReShade's presets (`reshade/presets.rs`): a mod's preset inside `reshade-presets` can be picked (as a copy); a copy belongs to its mod, not to whatever lies at that path; one deleted outside Stroma doesn't hide the mod's; a new name goes into every setting that names the preset; a mod's unreadable `ReShade.ini` is passed over. Installing ReShade holds when only its effects fail, and Retry gets those. The search for the faulty mod plays with the profile's ReShade.
- TESTED: in the code; the report live too (an outdated reading is refused with a message, packed after reading again, no name or path in it). ReShade's page live in The Witcher 3's list: an install whose effects fail and Retry, a preset from `reshade-presets`, one deleted in File Explorer, a new name, an unreadable `ReShade.ini`. Parity checks `palette_bg`, `modlist_bg`, `contextmenus_bg`: sizes, keys and menus as before (colors weren't compared, the two had different themes). NOT tried: the search for the faulty mod with ReShade in a game.

## 2027-01-02, the folder DLL's note has its name (#142)

- Done: `pdh.stroma-vfs.toml` beside `pdh.dll` instead of `StromaVFS.toml` for all (`Note::path`, `vfs/src/folder.rs`). The earlier name is read while there is none of the new one, and goes as the note is next written or taken out. `tools/live/live.py` knows both (`is_note`).
- TESTED: the built DLLs in 64-bit and 32-bit programs (`inject.rs`); The Witcher hidden, over an earlier version's files, from Stroma and from outside, with its notice. NOT tried: a 64-bit game itself. An older Stroma started after this one takes the DLL for another program's until Check Game Files moves it out.

## 2027-01-02, Play Without Mods looks at the game's folder (#175)

- Done: before the start the folder is checked against Steam's record (`check_plain`, `commands/launch.rs`). Files that could be a mod's (extra or changed; not logs, settings by themselves, saves or missing files) stop it, and the game check's card asks: Clean Up, Play Anyway, Not Now. A yes counts for each file, apart from the one for a start with mods (`accepted-without-mods` in the game's `Verified` file), and a new file is named. Another Stroma's folder DLL goes out too; one that can't be read or removed stops the start with an error.
- A hidden test starts the game's exe itself here as well (`start_plain`), as Steam would open it on the user's desktop.
- TESTED in The Witcher, hidden: asked, Escape, Play Anyway, not asked twice, asked about a new file; nothing of Stroma's in the game or beside it. File by file the folder was the same after a session with mods, after the game was ended hard, and, once Stroma was open again, after Stroma was.
- **Known limit:** Stroma ended hard while a game plays with mods leaves its DLL in the game's folder until its next start, so a start from Steam in between plays them. The guide says to open Stroma once first.
- NOT tried: the start through Steam itself after the new check, Clean Up from this card (the same as the launch's), a game Stroma doesn't support, a folder Steam has no record of.
- #178: a list dragged out of the tab behind another lost its conflicts, as they are dropped while it doesn't show and only the half in use read them again. #177: the label of a picker's selected row takes that row's color. Both TESTED live with 121 mods.

## 2027-01-02, The Witcher 2's packed files follow the mod list (#169)

- 18 mods with packages (`.dzip`) from Nexus Mods were compared: nearly each has files that another one has too, and the packages' names decided, unseen.
- TESTED in the game: names count in capitals, the last one wins. `ZZ_UPatch.dzip`, the game's last patch, comes after names like `zzz`, so what was said below of the last name holds only before it. Mods from before the patch can have files that end the game at its start (one does), and nobody notices as long as the patch wins.
- So packages with files in common get names in the order of the list (`ZZ_Stroma_<number>_...`), before the patch. Only one further down than a user package with the same file is given to the game as a user package, as nothing else wins there, and only when it has no file of the patch; else the user package stays the winner and the Conflicts view says it isn't the list that decides. A loose file further up than the package is kept back. Packages that share nothing stay as they are.
- TESTED in play: a package called `aaa` below another one wins; two HUD mods, each below a HUD that is a user package, win. All 18 together start, and so do 8 with large overhauls among them; conflicts take 0.5 s with those, again 0.1 s.
- OBSERVED: HUDTweaks (Nexus Mods 132, from 2012) ends the game when a save loads, alone and as it is too: the mod's own fault.
- NOT tried: packages somebody put into the game's folder by hand that come after `ZZ_Stroma` by name; those win over the mods, and that isn't shown.

## 2027-01-02, The Witcher 2's mods for the documents folder (#169)

- Which package wins, TESTED in the game with four names: the game's own `pack0.dzip` comes first, then all others in `CookedPC` by name, the last one wins; a loose file wins over all. A user package (`Documents\Witcher 2\UserContent\<name>`, named in `UserContent.ini`) wins over the game's packages too, and the one listed last over the others. New adventures show in the game only as real user packages.
- So the plan changed: they aren't laid out for `CookedPC`. They stay in the mod under `UserContent\<name>`, in whatever layout the archive had them; the virtual folder shows each of them in the documents, by itself, and the game gets a `UserContent.ini` with the player's lines first and the mods' after them in the order of the list. Their `scripts.dzip` go into the merge with all other scripts. Nothing is written into the documents. The fault with `pack0.dzip` at the archive's top is gone with it.
- An archive with several packages that change one script in different ways (24 fields of view) asks which one.
- The merge, for this game only: what a mod left out of its copy of a script stays out unless another script uses it, what it moved into another script stays moved, and an event it left out stays out when it used functions that take something else now. Before, all of it was put back, as the copy could be from an older version of the game, and a slow-motion mod and a large overhaul didn't compile.
- TESTED, 17 real archives installed: all laid out right. TESTED hidden, does the game take the scripts: 10 sets, from none to 15 mods, and the two large overhauls each with others: yes. The two overhauls together: no, and Stroma says so before the start. The conflicts of 15 mods take 0.6 s, again 0.2 s.
- TESTED in play, a save loaded and walked, started by Stroma: a HUD, a slow-motion and a field-of-view mod with an adventure (the HUD and the wider view are there, the adventure is under User Content); Full Combat Rebalance 2 with two others; Master Witcher Redux with its camera mod. The game's folder and the real documents were the same after each run.
- NOT tried: an adventure played through, a package in the player's own documents with the same name as a mod's, an overhaul's new game. Known: two mods' `<language>_user.w2strings` in `CookedPC` aren't merged.

## 2027-01-02, ReShade as a mod (#80)

- Done: Mods > Install ReShade... puts it in as a mod, with a page of its own for the profile's presets, missing effects, add-ons and the banner. `src-tauri/src/reshade/`, `src-tauri/reshade-banner/`, `src/lib/workbench/reshade.svelte.ts`, `guide/play/reshade.md`.
- TESTED hidden in the games: in Skyrim (Direct3D 11) the mod's ReShade 6.9.1 is the one that loads, uses the profile's preset (an effect that inverts the picture), and leaves the game's folder alone; a preset switched in the game is written into the profile. The Witcher (32-bit, Direct3D 9) loads the 32-bit one; whether it draws wasn't to be seen, as such games open no window hidden. In The Witcher 3 (Direct3D 12) the preset and the profile's settings are used, but by a ReShade 6.8 that lay in the game's own folder.
- Windows loads a DLL in the game's folder first also when only another DLL asks for it (The Witcher 3's `libxess.dll` asks for `dxgi.dll`). #160's check read the exe's own imports alone and missed that; it follows the DLLs' now (`asked_at_start`), and ReShade's page says it too.
- The banner stays only for a red line: yellow tells of an update, or that the mouse hasn't moved. ReShade's standard build turns all add-ons off while a game uses the network, so the banner shows then (Skyrim's menu, 3 seconds). That is its protection against cheating and is left alone.
- TESTED in the interface, hidden: installing, an update found and made, presets used, added, dropped in (one refused), renamed, deleted, several selected, opened and used by the keyboard. The parity checks of the list, its menus and dragging are as before.
- Looking for a newer version by itself goes by Check for Mod Updates in the settings, which is off at first; the command of that name asks for ReShade too.
- NOT tried: a screen reader, without a network, drawing in a 32-bit game, a game that only loads ReShade's DLL later on.

## 2027-01-02, Report a Problem... (#69)

- Done: Help > Report a Problem... (and Output's "..." menu) opens a tab that shows what goes into a report: Stroma and the setup, its log's last 1 MB, the mod list, the plugins, the game's last run, a crash log of the last 14 days. Each has a box and its text to read. It packs what is ticked into a `.zip` in Downloads and opens GitHub's bug form with the version and the game filled in. Nothing is sent by Stroma.
- `report.rs` takes out the names of the Windows account, the PC and the Nexus Mods account, every folder (known ones by what they are, others whole) and what could sign somebody in. What is packed is exactly what was shown.
- TESTED with tests, and hidden in the real program with The Witcher 3 (141 mods) and Skyrim: every text searched for the PC's names and full paths, none left; by mouse, the order of Tab, a small window, the pack read again. NOT tried: the file dragged into GitHub's form, a screen reader.

## 2027-01-02, the review of what is new since 0.66.0

- `/code-review` over the app's part that had none yet (split view, comparing, copies of collections, the list's looks, themes, updates, the web view's end): 5 points, all right, all fixed, none ever in a release. A comparison or LOOT's messages in a group beside weren't read, or showed another game's; a renamed tab could meet another of its new id, and a file that takes an open one's place takes its tab too, but never from changes not saved; one profile's unreadable list left a new copy of a mod at each try beside a locked list; Auto Update could take a file guessed by its version. Not covered: the plugins for The Witcher 2 and 3 and Crimson Desert.
- TESTED: with tests, and hidden in the real program a comparison in the group beside after a restart, when a mod is switched, and swapped with both ways round open. NOT tried live: LOOT's messages of two games side by side, a file moved over an open one.

## 2027-01-02, the groups after a restart (#165, step 4)

- Done: the groups come back with sizes, tabs, locks, the active and the maximized one, as VS Code's (measured: shares of the room, not pixels; that a maximized one stays so is from its source, not seen). `State.toml` has `tab-groups` for it beside `tabs`, so an older Stroma still opens all tabs, in one group.
- A collection's or Nexus Mods tab in a group that isn't active is read at the start too.
- TESTED hidden with real restarts: three uneven groups with a lock, a maximized one, an empty one, one group. Two lists of one profile with 1,421 mods (the development build): a mod switched shows after some 8 ms in both, with 90 ms of work in one piece (60 with one list); splitting takes 0.1 s, the line between them drags at 60 frames a second. NOT tried: an older Stroma reading the new file (its `tabs` are as before), a collection's tab in the other group at the start.

## 2027-01-02, tabs dragged between groups (#165, step 3)

- Done: a tab, a whole group, a profile from the side bar or a file from the Explorer dragged into a group, to a side of it or between its tabs, with VS Code's sheet, zones and keys (measured before; `docs/VSCODE-PARITY.md`, "Groups of tabs"). Alt during a drag no longer goes to the menu bar.
- Joining two groups puts tabs both had with the ones that come, as VS Code does.
- The test VS Code shows its side bar again at each start: what ran before may have hidden it, which spoiled two checks.
- TESTED hidden in the real program: each zone, Escape, Ctrl, Alt pressed while the pointer rests, between two tabs, a group's only tab, a group below another and onto its strip, the same with a profile and a file, a folder (not taken). Eight parity checks.
- NOT tried: several files at once, a tab rested on while another shows, a screen reader (the same moves are commands and menu entries), High Contrast.

## 2027-01-02, two things side by side (#165, step 2)

- Done: groups of tabs as VS Code's. Split by the button, the tab's menu, View > Editor Layout and keys; lines that are dragged, double-clicked and meet at corners; go to, join, move, duplicate, maximize, lock, close. Each group has a list, a comparison or Home of its own. Two lists of one profile follow each other, and an open file is one text in both. What was measured, and where Stroma differs on purpose: `docs/VSCODE-PARITY.md`, "Groups of tabs".
- Found by the new check `groups_bg`: VS Code's new tabs aren't dimmed in a group that isn't active, whatever the theme's colors say. So no colors of their own for them.
- Two checks were put right: `modlist_bg` opens the folder's section in the test VS Code itself, and `layout_bg` really moves Stroma's panel again. It had left the command palette open, which spoiled the checks after it.
- TESTED hidden in the real program, on test data: everything above, with two profiles, two games, one file twice and two comparisons. Eleven parity checks. `drag_bg` still fails right after `modlist_bg`, by itself it runs.
- NOT tried: a mod dropped from Downloads into the other group's list, a screen reader, a running game's files with two groups, High Contrast.

## 2027-01-02, the groundwork for split view (#165, step 1)

- Done, with nothing to see: the tabs are a group (`editorgroups.svelte.ts`), what a mod list shows beside its entries belongs to a list of its own (`shownlist.svelte.ts`), and the editor area is one block in `Workbench.svelte` that is drawn for a group. There is one group so far.
- TESTED hidden: eight parity checks (tabs, mod list, drag, find, menus, side bar, layout, checkboxes) and three earlier live tries (comparing, locked lists, list and grid) go as before.
- Known: `drag_bg` right after `modlist_bg` fails, as that one leaves every group folded. By itself it runs.

## 2027-01-02, The Witcher 2's plugin, and script mods that go together (#169)

- Done: the script merger has a crate of its own (`plugins/red-scripts`), used by both games. `plugins/witcher2` reads and writes the game's packages, works out what each mod changed against the game's own scripts and gives the game one package with all of it, in place of its own, through the virtual folder. A mod may also bring single scripts unpacked. One that has all scripts in a single file works only alone, and the player is told.
- Tried and taken out again: a limit of 31 processors for the game, which is said to show no window with 32 threads or more. TESTED on a PC with 32: its window came at every one of some 12 starts with all of them, Steam's own exe unchanged, without Stroma too. The limit set by the folder DLL was gone again in the game, while it held in another 32-bit program; what undoes it is not known.
- Players are told once per game, the first time two of their mods change one script, that Stroma combines them and no merged version is needed; **Show How It Works** opens three short steps, also in the Help menu. The Witcher 3 has it too. **Show Conflicts** is there only when one of the mods loses something. The one line under the list about the lower mod winning (#125) never was about merged scripts, so the two don't meet.
- TESTED in the game through Stroma: a fix pack, a camera mod and a menu mod installed from their archives, merged in 0.2 s, played by both ways in (started by Stroma, and the exe by itself with Stroma's DLL in its folder, as from Steam): the menu's and the camera's changes are both there, 10 and 5 loads whole, the game's folder as before.
- TESTED: the camera mod switched off and on between three starts: the camera is far, as the game has it, and far again. And a used installation with ReShade and other DLLs in its `bin`, started by the game's own launcher, the
  file Steam starts: **Launch game** there brings the mods in, as far as the menu. NOT tried: the click on Play in Steam, which first asks to accept the publisher's user agreement.
- TESTED under load (the merged package in the player's documents), a save loaded again and again: 15 mods 100 of 100, a set of remastered textures and scripts 100 of 100, without mods 100 of 100; three mods 80, then the window was gone, once, with nothing in Windows' log, and run again 100 of 100: the cause isn't known, it didn't come back. The game's memory grows with each load to about 3 GB, and some loads near that take 13 s instead of 3, both without mods too.
- TESTED with real mods outside the game: 3, 5 and 15 of them merged; all 33 tried packages and the game's own are written as they were read.
- **Was wrong here:** that a mod's own package (`.dzip`, 114 mods on Nexus Mods have one) needs a switch in the game's settings. TESTED hidden: the game opens every package in `CookedPC`, whether `User.ini` names it, names none or has no `[Dlc]` at all;
  only `=0` there keeps one out. One installed through Stroma is opened too. Nothing to build.
- Mods made for the documents, tried in `CookedPC`: TESTED in the game, a field-of-view mod's scripts, unpacked, are merged and its wider view is there; its package is opened. The code puts an archive's top `pack0.dzip` at `CookedPC\pack0.dzip` (seen in a test), one in a folder of its own stays unused and the mod is marked.
- Which package wins when several have the same file: OBSERVED once each, a loose file goes before all of them, and a package named `aaa` lost to others while one named `zzz` was used (its broken file ended the game). INFERRED: the last name wins, so the mod list doesn't decide there. To be settled with a whole file before the
  packages are named.
- A compilation beside mods it already contains: TESTED outside the game with three real pairs (one compilation with three of its mods, in both orders, and two smaller ones): the scripts come out exactly as the compilation's alone, without a clash. Where its copy of a mod is
  another version, the differing lines show as a conflict already. So a notice about it, which Stroma could give, would change nothing for the player: recommended to leave out.

## 2027-01-02, a profile's own Game Output, and what an update would undo (#147, step 3, second half)

- Done: **Own Game Output** in a profile's menu: what the game and tools write goes into a folder in that profile, and only that profile plays with it. The folder is the switch, as with own saves. Turning it off keeps it aside or moves it into the shared one; of files that differ, the replaced one goes to the Recycle Bin.
  A copy of a collection's profile starts with one. Files open in tabs, the Mod view, clean-up, moving a library and the game's log all know which output is meant.
- A run remembers the output it was started with, so that a profile changed meanwhile doesn't get another one's files.
- Done: a collection's update first names which of your changes it would undo (a mod turned off or taken out, another version of it, its place), with **Update**, **Make a Copy...** and Cancel. Without such changes nothing is asked.
- TESTED live and hidden, on made-up copies of The Witcher 3 with 141 mods: a copy with its own output, turning it off and on again with the question before a file is replaced, and the update question with made-up answers of Nexus Mods. A harmless command run through the mods by two profiles wrote into the shared output once and into the own one once, found there what was in it before, and left nothing in the game's folder.
- NOT tried: a real collection, a screen reader, a folder-DLL game started from Steam with an output of its own.

## 2027-01-02, a copy of a collection's list (#147, step 3, first half)

- Done: a copied profile is based on the collections of its original (`copy-of` in `Collections.toml`) and gets none of their updates; its row and the Collections view say so, and its menu has Compare with Original. The original is followed when it is renamed;
  a copy of a copy keeps the first one. Installing the collection into the copy makes it an ordinary one again.
- Such a copy starts with its own saves, empty, and a notification offers to copy the current ones. Own Saves in its menu turns them off.
- Fixed on the way: the question whether a new profile becomes the main one could lose the keyboard to the profile's row.
- TESTED live and hidden, made-up data (The Witcher 3): all of it by menu and keyboard. Copying the saves was held back at the core. NOT tried: a real collection, a screen reader.

## 2027-01-02, a difference taken over (#166, step 2)

- Done: an arrow between the sides, `Space` and the menu take over what is selected from the left list into the right one, as one change that `Ctrl+Z` undoes in the tab itself: mods on or off, their place, version and options,
  rules, plugins. A plugin whose mod isn't on comes with that mod, and its arrow says so. A locked list isn't changed: the usual notification offers Edit This List or a copy.
- A mod's place is said by what stands above it in the left list and keeps its order in the right one too. The order among the mods comes before the separator, since it decides which mod wins. A test makes 500 pairs of random lists and takes everything over: no difference may be left.
- TESTED live and hidden, on made-up copies: The Witcher 3 with 141 mods (arrow, `Space`, menu, all at once, undo and redo, one list, a locked list), Skyrim with 81 plugins. Another version and other options only in the code's tests.
- NOT tried: a screen reader, a list of more than 1,000 mods in the window.

## 2027-01-02, the games' official modding tools

- **TESTED**, hidden, with test copies. Through Stroma the Creation Kit (Skyrim), its script compiler and REDkit's `wcc_lite` (The Witcher 3) see the mods, and what they write into the game goes to Game Output. Without Stroma they see
  none and write into the game's folder. REDkit's editor opens through Stroma, and the depot it generates has nothing of the mods' packed files, neither from `Mods` nor from `dlc`.
- **Was wrong, fixed:** a tool that is a mod was still named by the mod's folder in its command line, and was created there. So the Creation Kit as a mod didn't find the game's `steam_api64.dll`, nor its settings. Now it does its work whole.
- **Found, not built:** Steam can install the Creation Kit in a folder of its own, where Stroma doesn't look, and Stroma doesn't know REDkit. The plan is in #170.
- NOT tried: REDkit's editor with a whole project, its own way of putting a mod into the game, the game started from it.

## 2027-01-02, two profiles compared (#166, step 1)

- Done: the tab with both lists side by side or as one, the ways in, folding, moved mods, two versions, options, rules and plugins. What it copies from VS Code's diff editor, and where it differs: `docs/VSCODE-PARITY.md`.
- TESTED live and hidden, on made-up copies: The Witcher 3 with 141 mods (one turned off, one on, one moved, a rule), Skyrim with 81 plugins; by mouse and keyboard; a change to either profile while it is open, a profile renamed and deleted, the window's page loaded again, a narrow window, light, dark and High Contrast.
  For the deletion the core's answer was stood in for: in the test folder Windows refuses the Recycle Bin.
- Tested in the code only: two versions of one mod, other options. The comparing itself takes about 10 ms for 3,000 mods. NOT tried: so long a list in the window, a screen reader, a game moved to another library while its comparison is open.

## 2027-01-02, the app's pictures in true colours

- **Was wrong:** a capture of the app comes in the screen's own colours, with their profile beside it. A PNG keeps that profile, a WebP and a GIF don't: Stroma's blue (31, 156, 240 at the top of its logo) was 85, 154, 236 in the
  Nexus page's three pictures of the app and in the guide's `order.gif` and `themes.gif`.
- **Now** both picture scripts turn a capture into ordinary sRGB before it is saved (`true_colours`). **TESTED** on one real capture, as PNG and as WebP. The rule and how to check it are in `docs/GUIDE-MEDIA.md`.
- **NOT done:** taking those five pictures again. That comes with the release's own build, as all pictures do.

## 2027-01-02, The Witcher 2's script mods can be merged (#169)

- **TESTED**, outside of Stroma: The Witcher 3's merger, unchanged, on 33 real mods. Three of them come out as in a merge another user published; 15 at once give 12 clashes, all on lines that several mods change. The game compiles the
  results as a user package. The numbers are in the issue.
- NOT tried: the result in play, mods made for an earlier version of the game.

## 2026-12-31, the PC sleeps and wakes with a modded game open (#126)

- **TESTED** with the user, on the real screen: The Witcher 3 with a long mod list and a save loaded, the PC put to sleep (S3) and woken after ten seconds. The game stood still for a moment, then went on; a save
  loaded after it read 1.7 GB of files, the mods' among them. The user saw nothing wrong. That was the last open part of #126. NOT tried: hours of sleep, hibernation, other games.

## 2026-12-31, two games in one Lite backup (#133)

- **TESTED** hidden, in the real program, with copies of real archives: Cyberpunk 2077 and The Witcher 3 backed up together as Lite (3.1 MB as 19 KB, a zip each), then both restored into another library from the archives on
  the PC. All 52 files are the same. Both games had an own mod of the same name, and each kept its own.
- **Found and fixed:** the game was on Home twice then, with nothing to tell the two apart. The card names its library in that case, in all three views (seen), and so does the search for a game (not seen).
- Left of #133: a real download from Nexus Mods into a restore, which needs the user.

## 2026-12-31, a notice when Stroma runs as administrator (#156)

- Windows then blocks files dragged in from File Explorer. Stroma says so at its start, with how to turn it off, until Don't Show Again. Not where User Account Control is off, as nothing is blocked there.
- **TESTED:** the unit test, and that a normal start shows nothing. **NOT tried:** a start as administrator, which needs the user to answer Windows' question.

## 2026-12-31, the window's page crashes while work runs (#156)

- **Was wrong (CODE-INSPECTED):** the page was loaded again and knew nothing of the work the core went on with: nobody could see or cancel it, the PC could fall asleep over it, and the same import could be started a second time beside it.
- **Now** the core tells all work that can be cancelled to stop, downloads to pause, and loads the page once it has (at most ten seconds later). The message says so only when there was work.
- **TESTED** hidden: the page's process killed while an import copied. The window was back after 2 seconds, the half copied mod was gone, and the next import brought the rest: 3,004 files, all the same as their originals.
- Not tried: a download that is paused this way (it goes the way of Pause), and work that can't be cancelled: it goes on unseen, as before.

## 2026-12-31, the first start without internet (#125)

- **TESTED** hidden, in the real program, with its requests sent to a proxy that isn't there and a made-up Steam: a game is added by its cover, its list opens, and the Nexus Mods page and the Collections view say
  that they couldn't connect, with Try Again. What is downloaded in the background (7-Zip, Cyberpunk 2077's file names) only goes into the log and is tried again when it is needed.
- **Found and fixed, tried again after it:** Check for Mod Updates said "Every mod is up to date" where there was nothing to check; and the look at a new game's folder, which nobody asked for, showed an error when
  Steam has no list of its files.
- Not tried: checking mods for updates while offline (its message is in a unit test), signing in while offline.

## 2026-12-31, bringing mods over from Vortex at the first start (#125)

- **TESTED** hidden, in the real program, with a made-up Vortex setup (4 mods, 2 profiles, one rule for the order, its mods still in the game's folder) through the first start's card: mods, what is on in each
  profile and the order came over right, and Vortex's files stayed as they were.
- **Found and fixed, tried again after it:** the profile active in Vortex opened, but Default stayed the main one, as Vortex's own "Default" had filled the empty one. A main profile that the user picked after an import
  that was stopped stays (unit test only). And the message named Vortex's mods in the game's folder only as "1 thing needs a look"; now it says it.
- **Started from its exe right after that**, without Stroma: a stand-in for the game got the files of exactly the mods that are on in the main profile, and none with the folder DLL taken away.
- Not tried: a real Vortex setup, Take Vortex's Mods Out from this report, and a start from Steam or by a shortcut right after adding (the same exe and DLL).
- The parity checks `motion_bg` and `palette_bg` run through again; nothing new in what they show.

## 2026-12-31, The Witcher 3 crashes while it loads, without Stroma too (#126)

- **Seen:** with a long mod list the game crashed about once in fifteen to twenty-five minutes of nothing but loading a save. The question was whether that is Stroma's doing.
- **TESTED** hidden, on a copy of the game as Steam installs it, with the same save, loaded again and again, and a debugger that catches the crash. With Stroma and three small mods: 3 crashes in 218 loads.
  Without Stroma, the same mods lying in the game's folder, and older settings: none in 357. **Without Stroma and with the very same settings: a crash after 41 loads,** in the same part of the
  game's code as with the long list. So it isn't Stroma, and the first comparison misled because the settings weren't the same. What in them does it isn't known:
  without the eight lines about ray tracing and drawing that mods' menus had added there were no crashes in 350 loads, but with only either half of them gone it crashed again, after 176 and 191
  loads. It is too rare to follow further. The game crashes by itself; that Stroma makes it a little likelier isn't ruled out (with the same settings 3 crashes in 218 loads with it, 1 in 41 without).
- **Found on the way and fixed:** The Witcher 3 comes with old copies of `Wldap32.dll` and `normaliz.dll`, which Windows never takes from there. Stroma loaded them as if they were a mod's
  (`Proxies::find` in `vfs-hook/src/asi.rs`). They stay unused now. It had nothing to do with the crash.
- The tests of the hook left the output of each child program in the Temp folder, thousands of small files by now: gone.

## 2026-12-31, parity checks after the mod list's new look

- `drag`, `checkboxes`, `layout`, `notifications`, `settings`, `statusbar`, `scrollbars` and `sidebar_keys` ran against VS Code: no new differences but one, fixed: a side bar or panel closed by dragging came back at its smallest size.
- `scrollbars_bg` and `sidebar_keys_bg` had stopped working (a library's old place, a view with two sections): repaired. The first one writes into a test library only and refuses any other.

## 2026-12-31, a web view that ends (#156)

- Seen first, with the test's own processes ended: without its page Stroma showed Edge's error page; without the whole web view a gray window that couldn't be closed, as the page is asked first.
- `web_view.rs` hears of it (`ProcessFailed`): the page is loaded again and says so; a page that ends before it has drawn, or a web view that is gone, leads to Windows' own dialog, and then Stroma starts again.
- TESTED live, hidden: both, with the tabs back afterwards and the keys at work; the graphics process, which WebView2 starts again by itself. **Not tried:** work running meanwhile, a page that ends again at once (tested in the code only).
- Left of #156: Stroma run as administrator, where Windows blocks files dragged in.

## 2026-12-31, long work and Windows (#154)

- One place tells Windows of all running work: `atwork.ts` takes it from the one list of it (`operations.svelte.ts`) and the small tasks, `at_work.rs` passes it on. The import's own way of keeping the PC awake is gone.
- **Awake** while something runs, not while it is paused or still asks what to do. **Taskbar button:** the share of all running work together; none for work shorter than 150 ms or paused.
- **Shutdown:** CODE-INSPECTED: the window library ends the program at once (`tao`, `WM_ENDSESSION`), without Stroma's own question, so a text that wasn't saved was lost. It waits for those only: work cut short goes on or is taken back later, and changes to a mod list are kept anyway.
- TESTED live, hidden: the PC's state over a made-up download; Windows' question, sent to the test's window only, with a changed file, after undo, after saving, and a critical shutdown, which isn't held up. **Not tried:** a real shutdown with Windows' own page, how the taskbar button looks, the PC really staying awake for hours, on battery.

## 2026-12-31, a mod's DLL whose place is taken is told before the start (#160)

- **Done:** the second part. When a mod that is on brings a DLL that the game's exe loads by itself, and the game's own folder has another build of it, the mod has a warning in the list and the
  start asks once, with **Check Game Files** beside it (`games/taken_places.rs`; `stroma_vfs::image` reads a program's import table without loading it). When the game came with that DLL itself, there
  is only the word that its own is used. All games whose mods reach them through the virtual folder have it, not only those whose plugin judges versions.
- **TESTED:** hidden, with a real list and a game's folder that still has two old DLLs: both warnings, the question, and the way to the files found. All tests of the core and the interface.
  In the real game with a long list the session's log says of both that the folder's own were used
  (#160's first part). NOT tried: the question by keyboard alone beyond its first focus, a DLL the game came with (tested in the code only), that message's window on the screen.

## 2026-12-31, a collection's list is locked (#147, steps 1 and 2)

- **The lock** is a file of the profile (`Lock.toml`, `library/list_lock.rs`): locked, edited, and the mods the user agreed to change. A new profile made for a collection gets it once all its mods
  are in. The core refuses what changes the list; the interface says so once, with **Edit This List** and **Make a Copy...** (`listlock.ts`). Playing, saves, settings, tools and notes go on.
- **Shared mods:** a new version of a mod that a locked list has on goes in beside the old one, always; the unlocked lists take the new one in its place. Changing or deleting its files asks, and marks the list edited.
- A revision's mods go in right below the ones they replace, which go off once the revision is whole. Undo doesn't reach back behind a lock: half a revision would be neither.
- A lock that can't be read counts as locked, so nothing changes by mistake.
- A review found twelve faults, all fixed: a second collection went into a locked list, a reinstall was asked about and then refused, a new version could lose the old one's place, a lock could be missed when cut
  short, and more. A locked list takes its own collection's next revision and nothing else.
- TESTED live, hidden, on made-up data: locking, the notice with both its buttons, a copy, the core's refusals, a file nobody waits for, a revision's file by both ways (new, and as an update by hand), another collection, a
  reinstall before and after agreeing. NOT tried: a real collection from Nexus Mods up to its lock, dragging onto a locked list, Auto Update, a screen reader.

## 2026-12-31, menus for several selected items (#164)

- **Every list** has a menu of its own for several selected items, with only what works for all of them: mods, separators, downloads, files, saves, backups, conflicts. One question and one message for
  all, naming what was refused. Space turns the selected mods on or off together. Reveal opens one Explorer window per folder with all of them selected, at most ten.
- Left out on purpose: Rename, Reinstall, Choose Where Files Go, Show Conflicts and notes (each is about one), and a new separator over the selected mods.
- TESTED for real: Reveal, two files of three selected in one window, the missing one does no harm. TESTED live: Shift+Down, Space and the menu key in the mod list.
  NOT tried: the other lists' menus live; tracking and endorsing several (held back in tests).

## 2026-12-31, mods that are off can be hidden (#167, the user)

- **One switch per profile**, in the filter menu and the View menu, with "N hidden" beside the View button, which shows them again. A mod just turned off stays, dimmed; a mod jumped to or found
  by the search shows; moving goes by the whole list, so hidden mods keep their place. Clearing the filters leaves the switch as it is.
- TESTED live: the switch, a mod turned off that stays, undo, the search, the Turned Off filter, the count, Grid and both lists. NOT tried: dragging past hidden mods, a screen reader.
- The five comparisons with VS Code for the parts touched (tabs, side bar, mod list, menus, find) are as before.

## 2026-12-31, Clean Up asks twice and says what it means (#161, the user)

- **Done:** `SureButton.svelte`, a button whose first press asks in the button itself. A double click, a held Enter, Escape, leaving it, or changed ticks don't get through. It replaces the
  separate question before Delete for Good. The card says above the files that the setup may not work the same again (`lib/cleanup.ts`), and when Steam won't restore because a changed file stays.
- A game without a plugin: the card only lists what was found, adding it says that its folder stays, and the core refuses both ways of cleaning (`ManagedGame::may_clean_folder`).
  In the import report **Take Vortex's Mods Out** asks with the usual question, as it is a link in a text; for such a game it isn't offered.
- **TESTED** hidden with made-up games: every way back, the clean-up itself, Vortex's mods out from the card and from the report (a file in use included), an unsupported game added, 230 files, 800 × 560.
- **NOT tried:** a screen reader (the question is told through a live region), a clean-up that has Steam repair (the test holds it back).

## 2026-12-31, missing pictures from Nexus Mods (#157, the user's OK)

- **Done:** in List with Icons and Grid a mod without a picture of its own shows its Nexus Mods page's small one. It is loaded when the mod stays in sight, six at a time, and kept in
  `Cache/Nexus Mods/Pictures` by game and page (`nexus/pictures.rs`). Pages not read this run are asked for together, 50 in a request. An adult page's picture is neither loaded nor shown
  unless the account shows them; its file's name says that it is adult, so that holds offline too. The mods themselves aren't changed.
- **TESTED** with 141 real mods, hidden: a full window of tiles in 0.3 s, about 20 KB each; after a restart all from the kept copies without a connection. Offline (Stroma alone cut off):
  the kept ones show, the others keep the sign, nothing waits. Two adult pages, with an account that shows them, were kept as such.
- **NOT tried:** an account that hides adult content (in the code only), an import of over a thousand real mods. **Known:** a page's new picture isn't fetched again once one is kept.

## 2026-12-31, Grid (step 4 of #157)

- **Done:** **View as Grid**. A tile is the same markup as a row, laid out by CSS, so renaming, checkboxes, flags, parts and menus are the same code. `layOutTiles` in `lib/tree.ts` says where tiles
  stand, `lineStep` and `pageStep` what the keys do. The tiles of a page's files stand framed beside the page's own; **Hide Its Files** in its menu folds it by keyboard, in every view.
- **TESTED** in the real program, hidden, with 1,301 mods: all keys, Shift, dragging between tiles and onto a separator, the line at the end of a line of tiles, undo, renaming, Space, Alt+Down, find,
  sorting by name, a mod with parts, without cards, three themes, a narrow window (two tiles in a line). 5 ms a frame, 10 to 11 while pictures are read the first time.
- **Found by trying:** a selected tile had no fill, the picture hid the focus outline, and many flags cut off the update flag: tiles leave out Tracked and Endorsed.
- **NOT tried:** a mod on its way in the grid, mods in the game's own folder there, files dropped from Windows, a screen reader, a screen at 200 %.

## 2026-12-31, List with Icons (step 3 of #157)

- **Done:** **View as List** and **View as List with Icons** in the View menu, the headings' menu and the Command Palette (`view` in State.toml). A mod's own picture (`Mod.toml`) is
  read only when its row stays in sight, made small once and kept (`modpictures.ts`, 400 at most). Nothing is asked of Nexus Mods. An adult page's picture shows only as the account
  has it, where Stroma knows the page. Rows have heights of their own now (`layOut`).
- **TESTED** in the real program, hidden, with 1,301 mods and 976 made-up pictures of 1920 x 1080, some missing or broken: scrolling costs 6 ms a frame as without pictures (12 while
  they are read for the first time), a drag lands where its line is, renaming, Page Down, Game Output, three themes, a narrow window, kept in State.toml.
- **Found by trying:** the shared picture's fade made each frame twice as long, so the list draws its own.
- **NOT tried:** a real mod's picture from Nexus Mods, webp and gif files, a screen at 200 %, a screen reader.
- **Known:** mods brought over from Mod Organizer 2 or Vortex have no saved picture and show the package.

## 2026-12-31, a page's files as a group in the mod list (#146, step 2 of #157)

- **Done:** files of one Nexus Mods page that lie next to each other show as a group: it folds, has a checkbox for all, and is moved, dragged, updated and deleted as one. Only sorted
  by Priority. A drag says whether it joins, leaves or splits a group. A page's further file lands right below its last one. **Bring Page's Files Together** gathers files that lie
  apart, and asks first when that changes which mods win. The groups are only a view: the saved list is as before.
- **TESTED** in the real program, hidden, on test data: mouse and keyboard, dragging, undo, find, sorting, the delete question, placing a further file, bringing together with its
  question; 1,301 mods (6 to 7 ms a frame, a group unfolds in 18 ms); four themes and a narrow window. `modlist_bg` and `drag_bg` ran. Unit tests for the grouping and the moves.
- **Found by trying:** the question about winners was skipped while the conflicts were still being read. It waits for them now, with progress in the status bar, and says so if they
  can't be read.
- **NOT tried:** a screen reader, a group's update button with a real download, a mod with parts inside a group, groups in a list without separators, dropping at the end of a folded
  group.
- **Known:** which files of a group were on, when all are turned off, is remembered only until Stroma closes.

## 2026-12-31, the Nexus Mods page written anew, and the docs pass

- **The page** has one source now, `docs/nexus/` (before: a copy here and one on the `nexus` branch): about 400 words in sight, the rest in spoilers with links into the guide,
  artwork made by `tools/media/nexus_page.py`, which refuses a picture whose text doesn't fit. The first version was seen on Nexus Mods; after that the games got a part of
  their own, the comparisons became tables, and the look flatter. TESTED: the builder's own checks, and the preview looked at. NOT tried on Nexus Mods: animated PNGs, spoilers.
- **New idea** (the versions before it are in the history): one barrel of Skyrim that three real mods want, first as a film, then in the app itself, then all 30,884
  files like it. Text is text, artwork stands on the page without boxes. The films are a fifth of their size, as pixels that stay the same aren't saved again.
- **The app's pictures** show it with 22 real Skyrim mods, so it works out the conflicts itself, and what it asks after Skyrim's update from 1.6.1170 to 1.7.104.
  TESTED: the builder's checks, every link, the preview closed and open, the films frame by frame. The film plays on Nexus Mods too (seen by the user).
- **Before it is public:** a release with Move, Try Out and the Theme Designer, which it names; the numbers measured again with that release; the sign-in (#32); the AI tag;
  new pictures for the guide: nearly all of its are older than the mod's page (#130), Home (#125) and the mod list on cards (#157), and some have made-up mods in them.
- **`docs/VFS.md`** says what is built.
- **`docs/ARCHITECTURE.md`** was one table with cells of up to 3,600 letters (239 KB). It is a map now, with a line for each part; `src/lib/architecture.test.ts` fails when a part
  of the core is missing there or a file it names is gone (TESTED with four such faults). The details are on top of each file, where they were already.
- **`docs/ROADMAP.md`** says where Stroma stands, what is planned and the decisions as they hold today; how Crimson Desert was to be run before the file system could is
  gone, what to check after its updates is in its plugin's README. Other stores than Steam had no issue: #162, for the user.
- **`docs/PERFORMANCE.md`** has the starts of Skyrim's large list, and the program itself measured again: smoother than in November, but the start takes 0.8 to 1.1 s, over its
  limit (#163). `measure.py` still looked for the mod list as it was in November; it makes a library of its own now and runs on a hidden desktop. TESTED: three whole runs.
- **`docs/CRIMSON-DESERT-FORMATS.md`** is for people who make mods now, a third as long and without the handover from 12-27. **`docs/ADD-A-GAME.md`:** its steps were done once with a
  made-up game, with a typing mistake too; the line for a game's number on Nexus Mods didn't work in a browser and is one for PowerShell now.
- **The page's look is settled** (the user, 12-31). **Next in the pass:** README, the guide in batches with real mods in its pictures, `docs/SAVES.md`, `tools/live/README.md`.

## 2026-12-31, mods whose file isn't known, and a new version under another name (#159)

- **Done:** a mod without a file number is checked by its version: the page's one file of that version, else the page's only main file as a "?" when its version is higher. Auto Update leaves
  those to the user. What can't be told is named by Check for Mod Updates. An install from the same page with at least half of the files the same asks Replace or Keep Both; so does the same
  file again when its archive is gone, and its button says Reinstall. The core's questions say what the Recycle Bin doesn't take, when the question about that is off.
- **Point 5 of the issue** needed nothing: Replace keeps the mod's name, and its conflict rules with it. Rules of a deleted mod stay on purpose, for when it comes back.
- **TESTED** live and hidden, a copy of a list of 141 mods with real pages: three mods made unknown (one offered with "?", two named), the question with Escape and with Replace.
- **NOT tried live:** the Reinstall button, the texts with the question about the bin turned off, an Auto Update held back. Not built: telling before Delete that the bin is off for a drive;
  Stroma asks once the bin refuses.

## 2026-12-30, starts from outside, and a real list updated through the window (#126, #158, #159)

- **TESTED** on the real screen with the released 0.66.0, one start each: The Witcher 3 from Steam (through its REDprelauncher), from its exe and from a shortcut. The mods were
  mounted each time and the notice showed. Saves and settings stayed as they were.
- The game itself then stopped at a script error: an old result of Script Merger, imported as a mod, and a newer mod both had the same function (#158).
- **TESTED** hidden: a list of about 140 mods updated as a user would, by the window only. With the old result gone and the updates in, a launch from Stroma compiles all scripts and
  reaches the main menu. What was missing on the way is #159: mods that are never checked, and a new version under another name that lands beside the old one, matter most.
- **TESTED** after the update: that list through the tour with a copy of a save (165 s, hidden: walking, riding, weather, travelling, saving), and once more from Steam, now to the
  main menu with the mods. An older DLL in the game's own folder wins over a mod's, and Stroma only says "didn't load" (#160).
- **#158 is built** (unreleased): a function in a class that a mod's annotation adds as well is told on the mod's row and before the start. TESTED on that list's scripts as they were (it
  names the one that stopped the game) and on all its mods now, where it found two that can't be on together. The mod's row says it in the window. The question before the start has it too (12-31). NOT looked into: what the game does where its own script has
  the function already.
- **TESTED** on 12-31, one start each from Steam on the real screen, with real lists: Hogwarts Legacy to its start screen, Cyberpunk 2077 (344 mods on) past its first screens.
  The mods were mounted and the saves stayed as they were. Of #126 only sleep and wake is left, with the user there.
- The live tests take another port when Windows has reserved 9377 for itself: a Stroma in a test came up then without being reachable.

## 2026-12-30, what mods leave in saves: the rest (#128)

- **TESTED** hidden, one run each. **Skyrim:** something worn is gone after one save without the mod, its quest starts anew, and a save made in a place of the mod loads somewhere else.
- **Hogwarts Legacy** is the other way round: names of things no file of the game knows stay in the save, also what is worn. Put into a copy of a save for this (`savelab_hogwarts.py`), no real mod.
- **Crimson Desert:** a save made with 28 mods loads and plays without them. No mod with an item of its own was among them.
- What Stroma does (copy the saves before such a start, name the mods) stays right: needed in three games, harmless in the others.

## 2026-12-30, very many files and a very large mod (#132, step 6)

- **TESTED** hidden with the real program (a debug build) on a hard disk, made-up mods, every file compared afterwards:
  - 120,000 small files (150 mods, 172 MB): Try Out 173 s, Keep in Both about 330 files a second. It was 85 before: copying, writing out and putting in place now go step by step for 512 files at a time (`mover::split`). Killed in the middle of it, it went on and everything was right.
  - one mod of 12 GB between two drives: Move 412 s, stopped within 0.3 s and gone on with; the way back killed in the middle and gone on with, 444 s, every block right.
  - the page never stood still for longer than 32 ms, at most 102 MB of memory.
- **FIXED after reading the trial's code again:** a power cut in Keep in Both left a half copied file in a mod, and Stop Trying then kept the mod as if the user had added it.
- **FIXED after a review of all of #132** (12-30, 11 points). The largest: after a power cut, Move Back took a file there for whole by its size and date, and deleted Stroma's; Keep in Both gave copies their places before the drive had them for good; a mod's original was deleted although Mod Organizer 2 had been opened while it was copied; a mod that a cut left in `On Its Way` came twice, or was lost, with a new import. Also: `meta.ini` as Mod Organizer 2 changed it during a trial goes along, a link among its mods doesn't keep a trial open, **Resume Paused Downloads** leaves paused moves alone, Move Back takes the paused move away, and a trial whose import failed halfway shows in the status bar.
- **TESTED:** in the core and the interface; five of the new tests were seen failing without their fixes. Hidden with the real program and a made-up setup of 24 mods: Move and Move Back on one drive and between two, killed 24 times; the three ends of Try Out, killed 27 times with the import, with a `meta.ini` changed meanwhile; the folder there was the same byte for byte after each way back. With a program called `ModOrganizer.exe` started while a mod was copied, the move stopped with that mod's original whole; after the next start **Resume Paused Downloads** wasn't offered, and Move Back from the report took the paused move away. FOUND there, FIXED: the report said "You stopped it" when it wasn't the user. NOT tested: a real power cut (that the drive empties its cache in time can't be seen in a test), and whether Keep in Both is slower for it (one more write to the drive for each 512 small files, and for each large one).
- **Move Back's bar counts bytes** (12-30), so it moves during one very large mod too. TESTED in the core only (40 MB, copied); not seen in the window.

## 2026-12-30, the mod list's look (before #146)

- **Decided by the user:** the groups of #146 are built as planned there, single rows when sorted by another column. **First** the mod list gets a look that reads less like a text editor; they choose from `docs/mockups/mod-list.html` (today and three others; the groups are in all but today's). Nothing of it is built. The first three (pictures, signs in words, filter buttons, lines between mods) were turned down: too busy, and no longer VS Code. The second three keep today's signs, colors and row height: 1 a tidied table, 2 a list as the Explorer's, 3 the groups on cards. **The user likes the cards best, as the new default, and wants the rest as options:** the UX pass and the plan are in #157, the mockup shows them (views, the View menu, dragging). The user agreed to it (12-30), cards as the default for everyone.

**Step 1 of #157 is built:** cards, titles that can be hidden, the View button. Rows stand where `layOut` (`lib/tree.ts`) puts them, the cards are drawn behind them. TRIED in the real program, hidden, with 1,301 mods: no holes while scrolling, 6 ms a frame with and without cards, dragging between cards and beside the rows, renaming, folding, sorting, Game Output, narrow windows, light, dark and High Contrast, the choice after a restart; `modlist_bg` and `drag_bg` ran. NOT tried: a screen reader, a mod on its way or a mod with parts on a card, the mods in the game's own folder. Seen besides: a move in such a list takes 0.8 s in a debug build, nearly all of it the core reading every mod again; not timed in a release build. **Next:** step 2, the groups of #146; then icons, then the grid.

## 2026-12-30, a drive that is full or pulled out (#132)

- **TESTED** hidden with the real program (a debug build) on a virtual drive of 8 GB, made-up mods, every file compared:
  - full halfway: import by Copy and by Move, Move Back, Move to Library..., and with not a byte left the three ends of Try Out. Each mod was whole on one side, no half mod in the list, the reason was said, and with room again the same action finished the rest.
  - pulled out halfway (detached by Windows) and put in again: Copy, Move, Move Back, Move to Library.... Nothing lost, all gone on with. Keep in Both was too quick to be caught in the middle, twice.
  - by chance a real power cut, seconds after a Keep in Both had finished and the drive had been pulled out and put in: all 1,464 files right on both sides, nothing shared, nothing half done.
- **FOUND, FIXED:** Move to Library... took its note away although the half copy on the missing drive couldn't be deleted (`take_back` took "can't be seen" for "is gone"), so each later move was refused with advice that didn't help. The note stays now, and the next start with the drive clears up. An import whose drive goes away stops with that reason; before, each mod left failed by itself and a path "wasn't found".
- **NOT tried:** a power cut in the middle of copying, a USB drive really pulled out (Windows may lose more of what it hadn't written yet), exFAT, what the window shows for these stops (the commands were called by the page's own way, not by its buttons).

## 2026-12-30, Enter while a word is put together (#156, one of its three points)

- **CODE-INSPECTED:** only the search box left the keys of an input method (Japanese, Chinese, Korean) alone; renaming, the input box and six other places took the Enter that confirms a word. **FIXED** in one place for the whole page (`src/lib/composing.ts`); Monaco's editor has its own way and still gets them.
- **TESTED** with made-up key events only. NOT tried: a real input method. Left of #156: Stroma run as administrator, the web view's process ending.

## 2026-12-30, mods merged in Mod Organizer 2 (#146, the part about imports)

- **CODE-INSPECTED** (Mod Organizer 2's `installationmanager.cpp`): **Merge** adds an entry to `[installedFiles]` in `meta.ini`, every other way of installing starts the list anew. **OBSERVED:** of about 1,600 mods in the setups here none has a second entry, so it is rare, and Replace leaves none behind.
- **FIXED:** Stroma took the newest entry for the whole mod, so an optional file's update could replace all of it. The others are kept now (`[[merged]]` in `Mod.toml`), the update goes by the first merged file that has one, Auto Update leaves it to the user, and `put` asks before anything replaces such a mod (update, Reinstall, sorting its files).
- **TESTED** in the core (reading, the choice of the update, `Mod.toml`), and hidden in the real program with a made-up mod folder and its `meta.ini`: it is marked when it comes in; Escape leaves every file as it was; Replace puts the one file in its place and takes the mark away. NOT tried: a mod really merged in Mod Organizer 2, the import window with one, a real update of one. Mods imported before this aren't marked.

## 2026-12-30, archives with odd names or endings (#155)

- **OBSERVED** in 1,540 different zip archives of mods for five games: one has a file name without the UTF-8 mark that isn't plain English, and it is read right. A decoder for other code pages isn't worth its complexity; #155 is closed with what would change that.
- **FOUND** by opening them all with Stroma's library: one is a RAR archive named `.zip`, which Stroma called damaged. **FIXED** (`install.rs` `Format`): how the file begins says what it is, its ending only where that says nothing.
- **TESTED:** a zip named `.7z`, a 7z named `.zip` and the beginning of a RAR archive in the core; the real archive unpacks with the 7-Zip call Stroma makes. NOT tried: installing that archive in the window; one with a wrong ending inside another archive (7-Zip is only fetched for those by their names).

## 2026-12-30, the wrong file offered as an update (#145)

- **Built** as decided with the user in the issue (`nexus/files.rs` `update_for`, `lib/updates.ts`, `PossibleUpdate.svelte`): only a file that Nexus Mods links is an update by itself. What only the name says, or that it is the only main file left, is a _possible_ update: a **?** in the mod list, the menu and the mod's page, with a card of both files. The answer is in `Mod.toml` (`[update-answers]`) and holds until it could be another one. Three or more offered files that differ by a number are variants. Every installed file of a page has a result of its own.
- **Decided:** a file that is installed besides, or is an older version of such a file, is never offered for another one. Of several files that could be it, only one that came later than a refused one is asked about. Refused files stay known through an update; the one said to be the update is forgotten once it is in. Two filters in the mod list: **Possible Update** and **No Longer on Its Page**.
- **Known:** where an author starts a new group on the page (Cyber Engine Tweaks 1.40.0), the update isn't found by itself any more: the user is asked once.
- **TESTED:** in the core and the interface; hidden with the real program and made-up updates on a test library: the signs, the card by mouse and keyboard, Escape, both answers and Ask Again with what they write, the notification, a very long description. NOT tried: a real pair of such files from Nexus Mods up to the finished update, Auto Update after an answer (tested in the code only), a screen reader.

## 2026-12-30, the Theme Designer (#141)

- **Built** (`ThemeDesigner.svelte`, `workbench/designer.svelte.ts`): one tab that changes the user's own theme that shows, so the window is the preview (the user: whoever changes a color sees exactly what it changes). Main colors per part, every single one under **Advanced**, a search, Reset for a color, a part and all, undo with one step per drag, hints for text that is hard to read.
- **Where a color is used** (`uses.ts`): read out of the page's style sheets, then checked against what each element really shows. The places are framed; for one that isn't on the screen it says when it shows. Parts that aren't always on the screen have a sample in their row (`ThemeSample.svelte`), which stands in the part's own list of elements (`themes.ts`).
- **The file** is changed line by line, so comments and changes made by hand stay, also when undoing. A file with a mistake is never written over.
- **The notice beside a game** gets the theme's colors too: the interface works them out and leaves them in `State.toml` (`notice-colors`).
- **Decided:** a built-in theme isn't changed; the page offers to make one from it. Deleting asks and uses the Recycle Bin.
- **TESTED:** 725 interface and 568 core tests; the real page in a hidden browser beside a made-up window: making, naming, marks, a change, undo, search, finding a part by a click, typed colors, copy, delete. Hidden with the real program: from the Color Theme list to a new theme, its name, a change, undo and redo, a change by hand with its comment kept, a restart, deleting (also where there is no Recycle Bin); a file that is broken, changed and deleted while it shows.
- **FOUND there, FIXED:** a new file had its explanation below the colors; the search box was cramped; the small bars offered colors that never show in them.
- **TESTED later that day,** hidden: themes based on both high contrast ones (marks, a change, the file), and the notice in a theme's own colors beside a stand-in program. FOUND, FIXED: based on a high contrast theme, the notice's buttons looked the same under the pointer.
- **NOT tried:** a screen reader, Windows' color picker itself, the notice's question after a game update in such colors.

## 2026-12-30, a single mod's outdated XML copy (#153)

- **Built** (`completed`, `merge::kept`): an XML file of the game that only one mod brings gets what the game added since, by the rule for several mods' copies: what is left as a comment in the mod's file goes, what is only missing stays. A copy that lacks nothing goes to the game as it is, byte for byte. Characters' looks and what covers a model aren't touched.
- **What was kept is told once at a start**, with the mod, the file and the first three entries; also where several copies are merged.
- **TESTED** with 28 real mods (a dry run, no game started): one key bindings file from before an update had taken eight entries away, among them keys for housing. They are back, and nothing of the mod's own is lost; every other file came out as before. All of the plugin's tests, Clippy.
- **TESTED in the game**, hidden, with the 28 mods: loaded, walked, fought, menus, saved and loaded again, whole. The launch answers with the three mods that lack entries, by name. NOT tried: how that notice looks in the window. **Left of #153:** the kept entries in Conflicts, with a way to take one out from there; until then a comment in the mod's file does it (in the guide).

## 2026-12-30, an import that moves the mods (#132, steps 3 and 4)

- **Built:** Copy or Move on the import's card (`other_managers/moving.rs`), for Mod Organizer 2. One mod after the other: its files come into Stroma, which of them became which is written down, the drive writes it out, then the original goes, file by file from that list. On the same drive each file gets a second name (a hard link) and loses the first one, so nothing is copied and there is no moment without a whole mod; between two drives each copy is compared as in Move to Library.... Pause, Resume and Cancel, also after a restart. **Move Back...** in the import report.
- **Another way than the plan:** a portion is one mod, not some by size. So the room needed is the largest mod's, and there is no portion to explain. On the same drive links instead of renaming the folder: an install lays a mod out by links anyway, and a rename would leave the original half changed at a cut.
- **Kept in the game's folder, `Moved Here`:** the lists, what the import takes out of a mod (`meta.ini`), and the profiles' lists of mods, as Mod Organizer 2 drops what is gone from them when it is opened. Move Back needs it.
- **Only copied, and the original stays:** a mod that was laid out with a file missing or made anew (one that was only an archive), one with a link to a folder in it, and Overwrite. Move isn't offered for Vortex, a library drive without hard links (exFAT), mods in a cloud folder, on a network drive, in a game's folder, or used by two instances.
- **FOUND in the window, FIXED:** on the same drive Pause did nothing until all was over; a program killed at the wrong moment left a temporary file in Mod Organizer 2's folder.
- **TESTED:** cut off at every step in the core's tests, both ways and back, links and copies. Hidden with the real program and a made-up setup of 24 mods (1,500 files): the card by keyboard, Pause, Resume, the report, Move Back, after which the folder was the same byte for byte; killed 14 times on one drive and 8 times between two.
- **FIXED after a review of it** (17 points, before it was ever out). The largest: the other manager's lists are merged instead of written over, so what was changed there after the move stays. A mod goes back whole or not at all. A drive that disappears stops the move instead of failing mod after mod. Move Back stays in the report after a later import, one for each setup. Programs inside moved mods become tools.
- **FIXED after a second review** (14 points): a change made while a mod goes back goes too (it is looked at once more before it leaves Stroma); a way back that is cancelled, refused or out of room leaves no half mods and keeps the order; a mod installed again in Mod Organizer 2 is never touched; hidden files stay hidden; lists that can't be read are named and kept.
- **FIXED after a third review** (12 points): Mod Organizer 2's lists get their lines before the first mod goes back, so opening it halfway leaves the order right. A mod waits in `Moved Here` while it is looked at a last time, where nothing clears it. Cancel is refused while a drive is away. Only one of import, Move Back and Cancel runs for a game. Two files that would be one there keep the mod here. A way back that lacks only its end is finished from the report; the order of a profile that was renamed there is kept, and named. **TESTED** hidden with the real program after all fixes: the walk again (card, Pause, Resume, report, Move Back: the folder the same byte for byte), and 32 kills at random moments, 19 on one drive in 5 whole tours and 13 between two drives in 3: no file lost or wrong.
- **NOT tried:** Mod Organizer 2 itself opening the folder afterwards, a real power cut, a drive pulled out, a full drive, hundreds of thousands of files, one mod of 50 GB, a screen reader. The PC isn't kept from being shut down meanwhile (only from sleeping): a shutdown is a cut like any other.

## 2026-12-30, Try Out with shared files (#132, step 5)

- **Built** (`other_managers/moving/trial.rs`): the import's third way. It is the Move that stops before it deletes, with a state of its own in `Move.toml` (`trying`). Every file is one under two names; what can't be linked is copied. Only on one drive, only for Mod Organizer 2, and not where its mods were moved before.
- **Where it shows:** **Try Out** in the status bar for as long as it lasts, as VS Code does with Restricted Mode; a click gives the three ways to end it and the report. The report has them too. Storage marks the mods' size as shared.
- **Keep Only in Stroma** goes mod by mod: only what is the same in both leaves Mod Organizer 2, and Move Back works afterwards. A mod that isn't the same by now stays there and gets files of its own here; one deleted in Stroma stays there and doesn't come back. It can be stopped between two mods; the rest is then still being tried out and can be ended in another way. **Keep in Both** makes a file of Stroma's own of each that has two names: asked of Windows, not of the list, as mods may have been renamed there since. **Stop Trying** takes a mod out only while Mod Organizer 2 has all of it; one that was changed stays with files of its own, and is named.
- **CODE-INSPECTED: nothing in Stroma writes into a mod's file in place.** What can change both: a program that somebody opens a mod's file with, a tool that runs without the mods, and Mod Organizer 2's own tools. The card and the guide say that.
- **FIXED after a review of it** (12 points, never out in a release, but on `main` for some hours). The two worst: Stop Trying could delete the only copy of a mod that had been copied and was gone from Mod Organizer 2 since, and Cancel on an interrupted Keep Only deleted the originals that were left. Keep Only was an import that went on until then; it has a loop of its own now. A file that can't be looked at keeps the trial open instead of counting as not shared, and what is shared is asked of Windows by the number of names, also after a rename. Ending one setup's trial leaves another's alone. A mod that could only be copied is named at the end of Keep Only, as its original stays. **TESTED** again after it, hidden with the real program: each of the three ends, no file shared afterwards. Stopping halfway and a mod renamed there: only in the core's tests.
- **FIXED after a second review** (11 points): a mod installed again in Mod Organizer 2 during the trial stays whole there; a deletion that was cut short is finished first when the trial is then ended in another way, so Move Back still knows the mod; files in the Recycle Bin don't count as shared; Keep Only works when the instance is gone, and is refused when another instance uses the same mods by now.
- **120,000 small files** (step 6; 150 mods, one with 30,000; hidden, on a hard disk, a debug build): everything the same after Try Out, Keep Only and Move Back; the page never stood still for more than 36 ms, at most 111 MB. Slow were two things. To learn which file is which, each was opened for reading, and the virus scanner reads such a file first: Windows is asked without that now, which also works for one that a program holds open. Try Out: 312 s before, 175 s now. Keep in Both took 15 ms a file, one after the other and each read back from the drive: small ones go together now, without the reading back, as the other manager's file stays. NOT measured yet: Keep in Both after that. A stop waits for the mod in work, 27 s for the one with 30,000 files (before the change).
- **FOUND and FIXED:** a read-only file couldn't be replaced by its own copy (`mover::copy_whole`), so one whose original couldn't be deleted in a Move stayed shared. Windows replaces it in one step now (`desktop::replace_read_only`). And a report of an import that went on told only of the last part: it is of all of it now.
- **Checked and not so:** deleting one of two names of a read-only file does not take read-only from the other.
- **TESTED** in the core: each end, cut off at every step, changed, added and deleted files, mods gone there, read-only files, without links. Hidden with the real program and the made-up setup of 24 mods: the card by keyboard, the sign, each of the three ends from it, the report. Mod Organizer 2's folder was the same byte for byte after the import, after Keep in Both and after Stop Trying; a mod changed in Stroma stayed and was named. NOT tried: a game played with shared files, Mod Organizer 2 opened meanwhile, the program killed while it runs (only the core's tests cut it off), a screen reader.

## 2026-12-30, themes of one's own (#141)

- **Built** (`themes.ts`, `colors.ts`, `ownthemes.svelte.ts`, the core's `user_data/themes.rs`): a file `User\Themes\<name>.toml` with a name, the built-in theme it is based on and the colors that differ, by ten parts of the window. It shows over that built-in theme, whose name stays on the page, so the rules for light and high contrast go on as they are. If the file goes missing, the built-in one shows (`color-theme` holds it, `own-theme` the file).
- **Another way than the plan:** the values that parts share (`--fg`, `--editor-bg`) get no names of their own. Each part's elements set them, and CSS hands them on to what is in there. A test keeps every value in exactly one part.
- A part has a few main colors; its other values keep their distance to the one they follow, in OKLab, and can be set by themselves.
- **TESTED** in the code, and the style sheet in a clickable preview in a hidden browser. **NOT tried:** any of it in the running program. **Left:** the designer (its preview waits for the user), the notice at a start outside Stroma, the guide and the changelog, plain names for the single values, and the secondary side bar, which sets its panels' background itself.

## 2026-12-30, moving that can be cut short (#132, steps 1 and 2)

- **Built:** one mover in the core (`mover.rs`), and **Move to Library...** to another drive uses it. Every file is copied, written out, read again past Windows' cache and compared by checksum; the old folder goes only after that, file by file from the list of what was checked. Until now it was deleted without a check. What was cut short is settled in the background of the next start, seen from what lies where, and Stroma says what became of it. The game's open tabs go with it.
- **Rules it keeps:** nothing is touched unless both libraries are really there (known by their ids, as another drive may get the letter); an old folder that was used since stays, and the game is then in both; a file reached through a link is never deleted; a game another Stroma has open waits.
- **FIXED after two reviews of it** (33 points, before it was ever out), most of them about what may happen between a cut and the next start.
- **TESTED:** cut off at every step in the core's tests, with links, read-only folders, a drive that is away, a removed library. Hidden with the real program, a made-up game of 2,000 files between two real drives, killed some 50 times over its versions, 5 of them with the last: each time every file was there once and the same, and the game in one library.
- **FOUND:** emptying the drive's cache for each file took 60 s for 2,000 files on a hard disk. Written out one by one with one such flush at the end: 5 s.
- **NOT tried:** a real power cut or a drive pulled out (a killed process proves nothing about those), a full drive for real, hundreds of thousands of files, exFAT, a drive mounted in a folder, Restart to Update in the middle of a move.

## 2026-12-30, a game that Steam moved (#152)

- **FIXED:** `Games.toml` counted as long as the old folder existed, which it often does (what mods and tools left there isn't Steam's to delete). Now Steam's word counts and the record follows; the record alone is for when Steam can't be read. Stroma's DLL goes along: out of the old folder, unless another Stroma keeps it there, and into the new one.
- **TESTED** with a made-up Steam of two libraries (`tools/live/moved_game.py`), before and after the fix. NOT tried: a real move by Steam, and one while Stroma is open.

## 2026-12-30, fast flights in Cyberpunk 2077 and The Witcher 3, and a mod's outdated script (#126, #151)

- **TESTED** hidden, **Cyberpunk 2077** with a whole Wabbajack list (Welcome to Night City): 5.6 km from the harbour in the north to the south and back, 150 m a second. Whole, 56 to 58 pictures a second, one pause over 50 ms (96 ms), at most 20.9 GB.
- **TESTED** hidden, **The Witcher 3** with 26 mods: 3 km from Novigrad through Velen and back, 80 m a second. Whole, 76 to 79 pictures a second, the worst pause 66 ms, at most 14.5 GB.
- **TESTED** hidden, **Hogwarts Legacy** with the mods of the test library, UE4SS among them, a finished game from Nexus Mods loaded: 3 km over the valley and back, 100 m a second. Whole, 111 to 116 pictures a second, the worst pause 59 ms. The step has to run in the game's own thread, once for each picture (`LoopInGameThreadAfterFrames`): called from outside it 250 times a second, UE4SS ended the game twice. The script is `tour_hogwarts.py`. **Crimson Desert** has no way to do this: nothing there moves the player but keys.
- **An hour with Cyberpunk 2077 and that whole list: NOT whole**, two of two. The first ended by itself after 16.6 minutes and 7 rounds, loading the save for the eighth time, with a check of the game's own (`dynamicBuffer.cpp`, "integer overflow"). The second played 18 rounds and ended after 42 minutes, some seconds after loading the save again, without a word from the game, its mods or Windows. In both the memory grew by about 0.25 GB and the handles by about 25 with every round (20.1 to 24.6 GB). **With only the list's frameworks the hour was whole**: 27 rounds, 18.5 to 24.3 GB, so the growth of about 0.2 GB a round isn't the other mods'. But at least once the memory jumped to 56.8 GB and back, and the first crash's message speaks of a list of 51 GB (a length of 4,294,967,281, which is -15). INFERRED: the same fault, which the game mostly survives. UNKNOWN: whose. The tour now says when the memory jumps: not in 12 more rounds, so it is rare. The next entry goes on from here.
- **Another order of plugins, and items in a chest, in a Skyrim save** (#128, [SAVES.md](SAVES.md)), TESTED with the made-up mod: another order changes nothing, there and back. Items in a chest are lost for good without the mod, like those the player has.
- **Rough handling again** (`rough.py`, a build of today's `main`): all 49 checks good.
- **What an update of a mod does to a Cyberpunk 2077 save** (#128, [SAVES.md](SAVES.md)), TESTED: one that only adds keeps all, one that renames its item and its script's number loses both for good.
- **Cyberpunk 2077, only loading** (`tour_cyberpunk.py ... loads`, a load every 8 to 9 seconds), TESTED hidden, to have that crash often enough to compare. The whole list: ended at load 111 and at load 43, both `0xc0000005`, some seconds after a load. With a debugger the second is in the game's own code: a worker thread reads a mesh whose index points behind its vertices. **Only Cyber Engine Tweaks: ended too**, at load 18, elsewhere in the game's own code (something already gone is let go of). So the list's mods aren't needed for a crash. In all of them the game keeps some 200 MB and 20 handles more with every load; the test ends it before Windows runs short. **The same without Stroma** (a copy of the game, Cyber Engine Tweaks in its own folder): ended at load 18 too, at the very same place in the game's code with the same calls before it, and with the same growth. That crash isn't Stroma's. **The whole list without Stroma** (all 394 mods copied into that game): ended two of two. At load 117 at that same place, and at load 32 with the check that ended the first hour: `dynamicBuffer.cpp`, line 96, "integer overflow". So both the crashes and the growth come without Stroma as well, and nothing is to be repaired here. The mesh crash was seen once, with Stroma only: INFERRED to be of the same kind. UNKNOWN: whether the game does it without Cyber Engine Tweaks (the test needs that to load), and which of the two is at fault.
- **An hour with Hogwarts Legacy** and the test library's mods, TESTED hidden: 45 rounds of the flight over the valley and back in 62 minutes, whole. 90 flights, the worst pauses 225 and 121 ms once each, all others at most 68 ms. Handles 2,700 to 2,810, 263 to 265 threads. The memory goes up and down by about 2 GB over five rounds, and the same point of that lay about 2 GB higher at the end than at the start (21.2 to 23.1 GB), slower towards the end. UNKNOWN: whether the game does that without mods too. The player's own saves and the game's folder were as before.
- **An hour with The Witcher 3 and 26 mods**, TESTED hidden: 41 rounds (walking, running, sprinting, the horse, a wolf, weather, travelling), whole. Memory between 12.4 and 13.5 GB from the first round to the last, 1,860 to 2,010 handles and rather fewer at the end, 116 to 121 threads. The game's folder and the player's own were as before. A first try had ended after 32 minutes: its helper's messages were cut off where the game cuts a setting (about 4,000 letters), so each round begins a new text now.
- **#151 FIXED:** a whole script file made for an older version of the game was carried to the installed one only when a second mod had it too. Alone, it now gets what it lacks as well: functions, variables, classes, names in a list. TESTED in the game with 28 mods from Nexus Mods: 26 compile, play and save, where 19 did before. The other two can't work there (one needs a script extender, one another mod); Stroma names both before the start. Played all the same, they still cost the merge, as the question says.
- **FOUND** in the tests' own parts: the plugin that times Skyrim's pictures went in circles with one of the Cyberpunk list's until the game's watchdog ended it, so the helper there times them itself; The Witcher 3 takes one name for each `@addField`, and switches a mod off without a word when its script doesn't compile. The tour stops at once then.

## 2026-12-30, a full drive (#126)

- **Built** (tests only): `tools/live/full_drive.py`, for a small drive made for it. It fills the drive to the last byte and tries what changes something: a mod on, moved, renamed, noted, installed small and large, updated, a new one, a separator, a profile, a setting, Play, a start of Stroma, deleting; then makes room and goes on.
- **TESTED** on a virtual drive of 20 GB (NTFS): each is refused with the file and the reason, no file of the library or the settings changes, Stroma opens with the same list, and with room again everything works without a restart. The game wasn't started.
- **FOUND and FIXED:** the mod list didn't open when a mod's folder had been added meanwhile, as it couldn't be saved; a new mod that couldn't be put into the list left its folder; an archive was called unreadable when there was no room to unpack it; the row of a mod whose folder is gone couldn't be deleted; and deleting a mod waited for ever, as Windows asks with a window of its own when the bin has no room for its note. Stroma asks itself now.
- **NOT tried:** a drive that fills up while a game runs, exFAT.

## 2026-12-30, fast flights, and starts of a large list (#126, #150)

- **Built** (tests only): `tour.py` and `tour_list.py` with `stream` fly straight across Skyrim's map and back, 270,000 units in 34 s each way, so that the land is loaded all the time; `frames.py` writes each picture's time. `tour_list.py start` times only the start, with the managers' windows open or closed, and with `cold=` after 80 GB of other files pushed the list out of memory.
- **TESTED** hidden, PC idle, a real list with 1,055 plugins and 196,594 files, in turns: 24 starts of 24 in memory and 23 of 23 after the other files reach the game's program. Stroma from its window takes 1.5 to 1.6 s for that, 2.0 to 2.7 s with nothing of the list in memory (once 5.7); closed, with the index of the time before, 2.3 to 2.4 s and 3.1 to 3.7 s (once 6.7). Both long ones were spent on whether the mods fit the game (4.3 and 4.5 s, else 1.3 to 1.8): what is left to gain for #150 is there. This isn't quite a restart: Windows keeps some of its folder lists.
- **The flight, a list of 90 plugins:** whole, about 60 pictures a second, the worst pause 98 ms. **With the large list** the game crashes on the way in both managers at one address (`SkyrimSE.exe+02E87CE`, an animated body whose surroundings are gone): five of five in Stroma, four of five in Mod Organizer 2, whose fifth ended before the save was loaded. Where both arrived, both flew as smoothly. So it is the game with that list, at a speed nobody plays at.
- **After that crash** the list's Crash Logger wrote its whole report or stopped after 15 lines and held the game: four of six in Stroma, none of four in Mod Organizer 2. OBSERVED in one held game: it asks Skyrim about the object the crash was in, whose memory was given back already, and waits for a lock in there. Nothing of Stroma's is in that thread. UNKNOWN: whether the difference is chance.
- **FOUND:** a test with `Stroma.exe --launch` while its Stroma is closed opens one on the user's desktop with the user's own data, as Windows' Explorer starts it. The README says so now, and the test uses `--play`. A game window that no longer answers held a run up for an hour; it is asked first now.
- What rewrote a `StromaVFS.toml` in a real game's folder on 12-30 was a normal start of Stroma, which looks after these notes.
- **An hour with Crimson Desert and 28 mods:** whole, 22 rounds of loading, walking, fighting and menus, at most 14.2 GB. The game's open handles rose slowly from 3,240 to 3,596. **The same hour without mods:** whole, 22 rounds, at most 12.9 GB, and the handles rose just as much, from 3,026 to 3,414. So it isn't the mods. Stroma was in both; Cyberpunk 2077, which was compared without it, took the same number more per load either way.

## 2026-12-30, The Witcher 3's script merges against Script Merger's

- **How Script Merger works** (read in the sources of the classic one and of Fresh and Automated; both are GPL, nothing taken): it merges chain-wise with KDiff3, asks the user at each conflict, and keeps the result as a mod with a list of the copies' hashes. Changed copies make it ask again; the mods' order among themselves and the game's own script aren't looked at.
- **TESTED:** 1,384 pairs of mods with one script in common (212 scripts, 48 mods from Nexus Mods and a real list), each merged by Stroma as at a launch and by KDiff3 as Script Merger calls it (`real_pairs`, `tools/live/merges.py`). KDiff3 needs the user in 899 of 1,384, and was given up on in 14. Stroma names a clash in 189 of the 899, and in 4 of the 471 KDiff3 merged alone.
- **FOUND and FIXED:** the check of a merged script only counted its braces, so a function that ended too early and one that ended too late passed together (51 pairs, nearly all with one large overhaul), and once the whole class came out twice; an unchanged function was taken for a broken one by a space at a line's end, which made whole functions of what goes together line by line (115 pairs); words taken out of a line that the other mod makes a comment were lost without a word; an empty line counted as a contradiction; a function that one mod changed and another's copy lacks came back as the game has it.
- What `merges.py` still lists as silently gone, in 5 pairs, was looked at: each is in a function named to the user, was renamed by an update of the game, or is part of two overhauls that split one function differently.
- **Finished merges** (`mod0000_MergedFiles`), which most lists bring: the game's first copy counted alone, so a mod that came to the list later had no effect. Now a mod of which no line of its own is in the merge is merged in, the merge winning. One with some lines in it was there when it was made, and what is missing was left out by its author. LIMIT: a mod updated or removed since can't be told from that; the guide says to switch the merge off then. A mod that only takes lines out counts as in it.
- **Kept in memory:** what came of a script (`scripts::ready`, by the files' dates and sizes, their order and the known versions; all scripts too where an old copy asked for a name), and what each mod's script says (`facts.rs`). Not on the disk: only the first look after Stroma starts would gain.
- **MEASURED** (121 mods, 2,201 files, release build, efficiency cores), the second look, before and after: a launch's share 1.53 s and 0.09 s; scripts that don't fit 0.46 s and 0.02 s; conflicts without a finished merge 0.62 s and 0.005 s, with one 0.01 s and 0.04 s, as mods are merged into it now. The first look after Stroma's start takes 1.3 s with a finished merge.
- `at_once` went from the app to `game-api`, for the plugins.
- **TESTED** in the game, hidden (`tour_witcher.py`, release build): 19 mods and a made-up finished merge that had one mod for each of two scripts. The others were merged into it, the scripts compile, no mod was switched off, and the tour is whole. NOT tried in the game: the large overhauls whose merges were broken, a real list's own finished merge.

## 2026-12-30, Crimson Desert played by itself, and lists two mods add to (#126)

- **TESTED** hidden (`tools/live/tour_crimson.py`): whole without mods, with a real profile (928 packed files, 20 plugins) and with 28 mods. The last save loads, the player walks, runs, jumps and fights, map and bag open, a save is made and loaded again. Profiles, the shared saves and the game's folder were as before.
- The window is 1152x864 or 2560x1440, by the mods; the tour knows both. A controller used in another game reaches the hidden one: `no_controller.rs`, an ASI plugin the tour builds, keeps it out.
- **FOUND:** an entry of an XML list was known only by nine attributes (`Name`, `Key`, ...). Lists named by another (`PartName`, `BoneName`, `ItemID`) were the last mod's alone: of two sheath mods, one lost its pike. And a whole list from a mod kept the mod's own wrong `Count`.
- **Built** (`merge.rs`, `xml.rs`): eight more names, used only where no two entries of a list share one; entries without any name no longer make the named ones beside them count as another list; lists a mod brings are counted.
- **TESTED** on 7,787 of the game's XML files (`merge` alone): a single mod's copy comes out as that mod has it in all 63,736 cases but for attributes the game writes twice; what two mods add to one list stays from both in 10,653 of 14,817, before 6,768. The rest have no name to go by. The dry run with the 28 mods: only the two files concerned changed, both as meant.
- **Built after it** (the user left the choice to Claude): what a mod's copy lacks was always taken out, also when the game only got it later. Now, where several copies of an XML file are merged, an entry goes only if the copy still has it as a comment, or if it shares its name with others of the list. Looks (`.app_xml`), models' covers (`.pac_xml`) and lists of packages are as before: what a mod leaves out there is meant. The rule comes from 56 real files, which are few. All Rust tests, Clippy; the dry run with the 28 mods has every entry of the game's texture palette again, and the entry one mod commented out stays out. The tour with the 28 mods and this build runs whole. NOT looked at in the game: a pike in its place, the tattoo and makeup menus. Open: #153.
- A run with a test library went to the folder Steam names, not the library's: #152. `game.py` stops now where the two differ.

## 2026-12-29, Hogwarts Legacy keeps its saves elsewhere (#114)

- **FOUND:** a profile's own saves did nothing. The game (1.0.2206568, updated on 11-05 and 12-02) keeps saves and settings in `%LOCALAPPDATA%\Phoenix\Saved`; Stroma knew `Hogwarts Legacy\Saved`. TESTED: the same folder when started bare, by its launcher, with and without that folder there before, and from a clean copy without any mod. So it isn't Stroma's start or a mod. UNKNOWN: which update moved it, or whether something else decides; REPORTED by a few players since 2023, and both are in PCGamingWiki's list. A start from Steam itself was not tried.
- The first pages (accessibility, terms) that earlier tests met came from the same: the new folder was empty. Steam Cloud still names the old folder.
- **Built:** a path in `[profile-folders]` can name a folder that is called either (`Phoenix|Hogwarts Legacy`). A profile has one copy, which the game gets for both; the shared one is the folder written to last (`profile_folders::pairs`).
- **TESTED** hidden with the release build: a profile with its own saves and settings starts at the title without the first pages, the game reads its save and writes into the profile's copy, the shared folder stays as it was. All Rust tests, Clippy.
- **The loading screen that stays: one character's saves, most likely not Stroma's doing.** TESTED hidden, each from a copy and loaded by the same script: two saves of one character (September 2025 and February 2026, played with many mods) reach the world, but the loading screen doesn't go within two to three minutes. The older one does the same at the same place in a clean copy of the game without Stroma and mods (only UE4SS, to pick the save). The newer one also with the 35 mods it was played with. What does load through Stroma: a new character's save, and two finished games of February 2023 from Nexus Mods (by what the game says of itself; no picture of them in the world). So neither old saves nor picking them by script is the cause. UNKNOWN: what is wrong with that character, and whether its saves load from the game's own menu. With the script mods and the UE4SS of February it also crashed in UE4SS once and stood still once.
- **TESTED** with a new character through Stroma, hidden: into the world (Ravenclaw's common room), the game's own save and one by hand land in the profile's saves, the shared ones stay as they were. NOT tried: walking about and mods that show in the world (the character takes neither keys nor movement by script on the hidden desktop).
- `tools/live/game.py`: while the game runs, `testing/runs/steer.txt` takes keys, clicks and pictures. Hogwarts Legacy takes keys that way, not clicks.

## 2026-12-29, the offer to open Nexus Mods links (#46)

- **Built:** at the start, when a game with a page on Nexus Mods is there and the links open with another program or none. Don't Show Again is kept (Dismissed Notices in the settings).
- **TESTED** in the window, hidden, the registry held back: another program, nobody, Stroma itself, another Stroma, both buttons, the next start. NOT tried: by keyboard, a first start without a game.

## 2026-12-29, what takes long before a large list's game starts (#150)

- **FOUND** (each step's time is in Stroma's log now, `steps.rs`): of the 3.8 s between Play and the game's program, with the files in memory, 1.7 went into reading all mods to see whether they fit the game's version, and then the same reading came again for the index.
- **Built:** a launch reads the mods once (`session::read`), for both. Looking for broken mods, the mod list's own look at every mod folder and the plugins' headers go several files at a time (`files::at_once`).
- **TESTED** (`tools/live/launch_steps.py`: 1,359 mods, 196,593 files, four starts each, hidden, PC in use): Play to the program there 4.0 to 4.4 s before, 2.3 to 2.5 s after. All Rust tests.
- **NOT measured:** a start with nothing in memory, as after a restart. One such start took 35 s: 18 s waiting for the game's turn, 7.7 s for the look at what fits, 6.5 s for the lists beside the index. The turn was most likely held by the mod list being read for the window (INFERRED: nothing else ran in the log). All three read many small files and should gain most.
- **Mods' DLLs before the C runtime (#63), TESTED** hidden: Cyberpunk 2077 with a list of 397 mods, the whole tour; Crimson Desert into the world, with 928 packed files and 20 plugins. A run of `game.py` that broke off left its game open: it now ends it, and refuses key names it doesn't know before it starts.

## 2026-12-29, Vortex's mods out of the game's folder (#149)

- **Built** (branch `app`): **Take Vortex's Mods Out** in the import report and in Check Game Files (`other_managers/vortex_out.rs`). A file is deleted only while Vortex has the same one; one that Vortex moved there goes back to its mods folder; any other goes to Found Files. The game's own files come back, and Vortex's list goes last, as after a purge of its own (it deletes the list, it doesn't empty it: CODE-INSPECTED in its public source). Refused while Vortex or the game runs, or a list can't be read whole. The import names a mod whose files Vortex moved into the game's folder, instead of bringing it in empty.
- **FIXED after a review of it** (13 points, before it was ever out): what becomes of each file is decided before any goes, and Vortex's list notes what is out before the game's own files come back, so a run cut short is gone on with and doesn't take those. A file Steam updated since stays, and its old copy goes to Found Files; so does Stroma's own DLL. A path two lists name is taken once. Nothing goes while Vortex's mods folder can't be read, or for a file that is only reached through a linked folder. Lists are found in every folder of the game. A mod an earlier import brought in without its files comes in again.
- **TESTED** hidden with the real program on a made-up game with a made-up Steam record, from the import report and (by keyboard) from Check Game Files, which finds the folder clean afterwards: linked files, a copy, a changed file, a moved one, the game's own, one Steam updated since, one in use at the first try. Linked folders, a run cut short and lists deeper down: in the core's tests.
- **TESTED with a real Vortex** (12-30, 2.12.0, hidden, its own user data, a stand-in game, 12 mods over 60 of the game's files), once with hard links and once with symbolic links: it deployed, Stroma's core imported the mods and took them out. The game's folder was the same byte for byte as before the deployment, Vortex's own mods were untouched, and every mod was whole in Stroma. Started again, Vortex asked nothing about it and deployed all files again. The test is `real_vortex` in `vortex_out.rs`.
- **NOT tried:** a real Vortex setup in long use, mods Vortex moved into the game's folder with a real Vortex (only made up), Vortex open meanwhile, Found Files on another drive without room.

## 2026-12-29, the review before 0.66.0

- `/code-review` over everything since 0.65.0 but the Lite backups, which had theirs: 4 findings, all right, all fixed. At the uninstall, a second account's file of the same name took the first one's place in the folder aside, and own saves that couldn't be read were only in the log, their library deletable without a word. An install that asks something fell out of the notification several downloads share. A settings or Game Output file could be saved in the editor while the game ran, though its tab says it can't.
- **TESTED:** the core's and the interface's own tests, with new ones for the first three. NOT tried: the editor's refusal beside a real running game (the uninstaller did ask once more while Crimson Desert ran, most likely that it is running: INFERRED, its text wasn't seen), a real round of downloads with an installer that asks.

## 2026-12-29, own saves when Stroma goes (#127)

- **Built:** the uninstaller names the profiles with saves of their own, says how many were made with mods and what that means without them, and copies them to the game if the user wants it. None there is replaced: the next free name or slot, and a folder in Documents for files whose name has a meaning. A copy that fails is told, with Try Again; left so, its library isn't deleted. **Remove Game from Stroma...** offers the same.
- **TESTED** hidden with the real dialogs on made-up games and saves (Crimson Desert, Skyrim; `STROMA_USER_FOLDERS`, which only a debug build knows, has the user's folders elsewhere): Cancel, leaving them, copying, copying twice, a place that can't be written, with the libraries removed. The questions before a game's removal: in the code only.
- **NOT tried:** a real game with the copied saves, a game running meanwhile, a full drive, Steam Cloud (it should take the copies for new saves of the game's at its next start: INFERRED).
- **TESTED** later, hidden: a Skyrim save made with a mod, under the name the copying gives a second one (`... (2).ess` with its `.skse`). With the mod it has the mod's three items and what its script remembered; without the mod the game loads it and saves, and both are gone, as the question says. Made by hand by the copying's rule, not by the uninstaller itself.

## 2026-12-29, Lite backups (#133)

- **Built:** a mod goes in as its recipe when Nexus Mods still offers its archive (asked by checksum, many in a request) and it can be made again from it; everything else whole. The recipe says which file of the archive each file is, by what is in it: how the mod was installed doesn't matter, nor how a later Stroma lays archives out (better than the plan's installing again by `Mod.toml`). Before a restore every archive is looked for; one that can't be had stops it, with Choose Files..., Look Again and Restore Anyway. Mods without their files wait in their places, a launch leaves them out, and the Restore page has a download for each.
- **TESTED** hidden with the real core: the Cyberpunk 2077 list of 397 mods, backed up as Lite (3 MB for 767 MB, checked in under two minutes with a debug build) and restored into another library from the archives on the PC: all 4,051 files the same, also when it was stopped after some 30 mods and gone on with. A small list with its archives gone: the missing mod is named, a wrong file refused, the right one taken, the others found again under other names. Without internet the card says so and restores what is here; a made-up download (a local file) fills its mod, and one that can't be used says why. The card by keyboard.
- **FIXED after a review of it** (17 points): one mod with a broken record, or a rar without 7-Zip, kept all others from being restored; a backup made while mods waited didn't name them; a stopped restore offered to download what is on the PC; an ordinary download took the game's lock; the list couldn't be changed while a mod was unpacked.
- **NOT tried:** a real download into a restore (Premium and free), several games in one Lite backup, an older Stroma with such a file (by its code it refuses it), a screen reader.

## 2026-12-29, a tour through The Witcher 3 (#126)

- **TESTED** hidden (`tools/live/tour_witcher.py`), whole with one mod and with 19, whose scripts Stroma merges: the last save loads, the player walks and runs, calls the horse, meets a wolf, sees night and rain, saves and travels. The game uses the merge and switches no mod off. The game's folder and the player's own are as before, but for logs that add-ons in the game's folder write at every start.
- **How it talks:** scripts can't write files, so the helper writes into the game's settings, which are the test profile's own.
- **Traps for tests:** a controller somebody plays another game with reaches the hidden game too, so its keys go from the test's copy. A comparison with `NULL` inside a text doesn't compile. The game names each mod whose script failed, so a script cut into small mods shows the faulty line in one start. It gives no reason for a mod, only for its own scripts: laid over `content0`, the mods' scripts get their errors named.
- **With all 28 mods the scripts don't compile, and that isn't the merge's fault:** eight bring whole script files made for an older version of the game, one needs a script extender that isn't there. One such mod costs the whole merge: the game switches it off, and with it what the good mods changed. Stroma says so after the run; saying it before is #151. The tour names compile errors and mods that were switched off, and counts neither as good.
- **NOT tried:** an hour of it, the same without Stroma, fights by the player's own keys.

## 2026-12-29, imported mods compared with their archives (#121)

- After an import a background task compares each mod with its archive; the report names what differs. Only installer answers are written by themselves, and only where a single set fits. Vortex's archives and installer choices are read from its state.
- **TESTED** on a copy of the real Cyberpunk 2077 list (395 of 397 mods have an archive, 0.7 GB): 392 the same, one really changed, two installers' answers found, in 34 s with a debug build. A left-out file the game has no use for (a readme, a licence) doesn't count: that was 16 of the first 20 finds. Four real Skyrim mods from Mod Organizer 2, whole in `Data`: the same. The folder of the archive that the other manager took for the mod is found from its files.
- **NOT tried:** a real Vortex setup, a list of hundreds of gigabytes, a game played meanwhile.

## 2026-12-29, a large Skyrim list imported and played (#63)

- **TESTED** hidden (`tools/live/listimport.py`): Nordic Souls, installed by Wabbajack with its own copy of Skyrim 1.6.1170. Both profiles: 1,359 mods with the same files, for each of some 193,000 files the same mod wins, and over 1,100 plugins are in the same order with the same switches. The game's folder and the list's stay as they were. It took between 5.5 and 7 minutes for 176 GB.
- **TESTED** hidden (`tools/live/tour_list.py`): the tour through Skyrim with its Community Shaders profile, one run whole in Stroma and one in the list's own Mod Organizer 2. The game reports the same number of plugins loaded, and no file of Stroma's mods changed. Moving at three times the speed now and then goes nowhere, in either manager (one run of Stroma's, two of Mod Organizer 2's): chance in the test, not the manager.
- **Three rounds in turns, files already in memory:** Stroma's three were whole, two of Mod Organizer 2's; its third crashed inside the engine on the way into the inn, which proves nothing about it. Its times don't count: the PC was in use.
- **FIXED, two faults of Stroma's:** folders of a mod that Stroma didn't know landed beside `Data`, and DLLs that wait for the C runtime's start (the preloader of Engine Fixes) were loaded too late, so that Engine Fixes ended the game. A test for each fails on the old code.
- **Found, not Stroma's:** Skyrim 1.6.1170 crashes as it starts when a newer Skyrim on the PC wrote the list of Creations (`ContentCatalog.txt` in the local application data): it can't read their new version numbers. Both managers crash alike, and both play once the file is gone. An import takes that file into the profile.
- **Not possible yet:** a list's own copy of the game. Stroma plays the one Steam has; the tour gives it a made-up Steam folder. A junction as that folder made the game crash at its start, real folders with hard links don't.
- **NOT tried:** the ENB profile (running ENB accepts its licence, which is the user's to do), an hour of it, a new game, the list's tools.

## 2026-12-29, a first Wabbajack list imported (#63)

- **TESTED** hidden (`tools/live/listimport.py`): Welcome to Night City (Cyberpunk 2077), installed by Wabbajack. Both profiles: 397 mods with the same files, order, separators and switches, and for each of some 4,000 files the same mod wins as in the list's Mod Organizer 2. The game's folder and the list's stay as they were. Details on #63.
- **TESTED** hidden (`tools/live/tour_cyberpunk.py`): the same list played through Stroma from an SSD, two runs whole. A save loads, the player gets off the bike, moves at three speeds, meets and beats somebody, travels to four places, sees rain and night, and saves. The scripts are compiled, the frameworks and their mods start, and the game's folder is as before.
- **What stopped it before:** from a hard disk that a download kept busy the game never got to its menu. The first run from the SSD loaded the save, then the test's own helper failed: Cyber Engine Tweaks gives mods no coroutines. In the next, whole one the player sat on a bike, so moving did nothing.
- **NOT tried:** calling the player's own vehicle (the game said no), the list in its own Mod Organizer 2, its second profile in the game, an hour of it.
- **A trap, with a guard now:** a test's library that starts a game takes the installed Stroma's folder DLL and note out of the game's folder. `keeping_beside` in `live.py` keeps them and puts them back, also after a run that was cut off (tried on a made-up folder).
- **Tests that measure need an SSD:** `STROMA_TEST_LISTS` names a folder for the lists' libraries. The tour through Skyrim ran from a hard disk.

## 2026-12-29, a tour through Skyrim in both managers (#126)

- **TESTED** hidden (`tools/live/tour.py`), three rounds each in Stroma and Mod Organizer 2 with the same mods, plugins, save and copy of the game: load a save, run at several speeds, fight, travel, go indoors, change the weather, save. The tour checks that both really did the same. All three of Stroma's ran whole. One of Mod Organizer 2's crashed inside the engine; one crash proves nothing about it.
- **The first crashes were the test's:** a jump straight from the inn to a place outside crashed Skyrim at the same address in both managers. The tour now leaves the inn first.
- **An unequal comparison is easily made:** in the round before, Mod Organizer 2 had no Game Output, so animations were missing and its times didn't count. It gets it now, and a run that did less is reported.
- **Speed:** not settled. A game of the user's ran at the same time, and the difference is within the noise.
- **FIXED:** starting a game that is a console program (SKSE's loader) from Stroma flashed a terminal window. Watched while starting: none any more. Tools keep theirs.
- **NOT tried:** the tour with a large real list, an hour of it, other games.

## 2026-12-29, Skyrim's tools again after a change (#116)

- **TESTED** hidden, with the real programs (`tools/live/toolchain.py`): Pandora, BodySlide, TexGen and DynDOLOD run, then the animation list, a body preset and a roof are changed. Each result is marked with the right mod, "Run ... Again" makes it anew and the mark goes; new textures from TexGen mark DynDOLOD's. The game's folder, the documents and the local settings are as before.
- **Three faults found, fixed with tests:** TexGen's result was marked right after its run, as its own files win over some it had read. Pandora's was never noted: it lies right in `Data`, so all it wrote was taken for its settings. DynDOLOD's and TexGen's `reads` missed a third of what DynDOLOD's own log names.
- **Pandora hung once** in some 80 runs through Stroma (nothing after "Preload finished"), cause unknown, not compared with Mod Organizer 2. Whole, it takes 4 s.
- **A trap for tests:** Pandora writes to the folder in its `Settings.json`, also when it is started from another copy of the game, past any file system of a mod manager. The tour checks that the PC's own game folder stays as it was.
- **NOT tried:** the mark on Nemesis' result, a long session with what the tools made.

## 2026-12-29, one notification for several downloads and installs (#143)

- **Done** (`lib/workbench/loads.ts`): `Operations` hands downloads and installs to it, other work is as before. A round goes from the first that runs until none does and nobody is being asked about one; each mod is one row from download to install, by its archive's name. One alone is as before and turns into the shared one in place. One message at the end, open with a reason and Retry per row when something failed. Files that wait for Install share one. VS Code's protection: of more than three within 800 ms the rest are only in the center.
- **Found on the way, by the tests:** the total shrank when a downloaded mod went on to its install; its bytes stay counted.
- **TESTED** hidden in a debug build with made-up downloads (Developer: Show Test Downloads and three more, dev builds only): one, then five, opened, one and all paused and resumed, hidden with Escape, the bell, the end, one cut off, three waiting for Install, all of it by keyboard with the focus kept; `ux-pass`'s checker (nothing new). `notifications_bg.py` against VS Code: the same boxes, order, motion and times.
- **Not tried:** real downloads from Nexus Mods, an installer's question among several live (only in the tests), 20 at once live, a screen reader, high contrast.

## 2026-12-29, the settings, a color per game and two menus (#131)

- **Done:** six groups with plain names; the keys in `Settings.toml` and their values are the same. A tab for the open game (`gamesettings.ts`): its status bar color (`status-bar-color` in its `Game.toml`), starts outside Stroma, downloads folder, the profile's own saves and settings, main profile. The search goes by everyday words and lists what is set elsewhere, with a way there. The account menu without a submenu, the gear menu in a new order.
- **Found on the way:** a box in the settings couldn't be ticked with the keyboard; `Space` and `Enter` do now. On Home a search for a game's setting found nothing; it now says where it is and opens a game.
- **TESTED** hidden in a debug build with The Witcher 3's test list: each search, the tabs, a color tried, picked, kept in the file and put back, the question for own saves over the page and Escape, the keyboard, the ways to the columns and to a game, the three menus, the checker of `ux-pass`.
- **Not tried:** the color picker's own window with a real mouse, the dark and high contrast themes with a picked color, a screen reader, a refused sign-in for real, `tools/parity/checks/settings_bg.py` against VS Code. The guide's older pictures still show the blue status bar.

## 2026-12-29, the Conflicts view timed, and pictures of the new page (#130, its end)

- **Timed in a release build** on the E-cores, hidden, 141 mods, TESTED: after a start the window shows after 1.2 to 1.4 s and the conflicts' rows after 2.5 to 3.0 s (three starts); after **Let the Other Win** the new winner shows after 0.9 s (14 times, 0.89 to 1.01 s). Reading them takes 0.65 s of it. The 6 to 13 s of before were the unoptimised build's; nothing to do.
- **Pictures** of a mod's page, a text file, the conflicts and the downloads: `tools/media/guide_pictures.py` takes all four anew.
- For tests: a `State.toml` that isn't valid TOML counts as a first start, and Stroma then adds the libraries it finds on the PC. Check it after changing it, and stop when a game shows that isn't the test's.

## 2026-12-29, folder listings, and several who write one file (#137, #136)

- **Listings** (`vfs-hook/src/details.rs`): sizes and times of files that lie in one folder are read from that folder's listing instead of one by one. 25,000 files of 50 mods in 200 folders: 0.96 s before; 0.13 s now with 50 files of a mod in a folder, 0.72 s with two or three; 0.02 s without the VFS. A folder's own time can lag behind in a listing, as Windows' own does (33 of 300 without the VFS). A program's start takes 56 ms more than without the VFS, about 50 of them in MinHook's search for the program's threads: left as it is, why is in [VFS.md](VFS.md).
- **A real game's start, timed** (Skyrim 1.5.97, 15,000 loose files, everything on a hard disk, hidden; TESTED): the menu came after 15.4 to 15.8 s through Stroma and 10.0 to 11.1 s with the mods in the game's folder. The cause (seen in the waiting thread's stack): Skyrim writes its `Plugins.txt` again and again and forces it onto the disk each time, and Stroma's stand-in lies in the library, on the slow disk. It is made anew for each start, so it isn't forced any more: 10.2 to 10.4 s now, 8.7 to 10.3 s with the mods in the folder, three starts each. Stroma's own preparing before it takes 0.7 to 0.9 s.
- **One copy per written file** (`cow.rs`, `whole.rs`): FOUND in the code, then shown by tests that failed: a second handle that wrote put the original back over the first one's changes, of 16 threads one write was left, and a crash left half a file that the next session served. Now all handles, threads and programs of a session share one copy, made whole under another name first. TESTED: 500 random runs of 150 steps on files give the same as without the VFS. TESTED live, hidden: Skyrim and The Witcher 3 with its list load a save and play. NOT tried: a power cut, a tool that writes one file from several programs. What still differs from Windows is in [VFS.md](VFS.md).
- **Files held by another program** (#126): settings, profiles and lists are replaced once a virus scanner lets go of them, up to two seconds; before, the change was lost (a test showed it). A game whose file can't be copied because the drive is full is told so. NOT tried: a drive that is really full.
- **A file open for writing is copied once**, no longer looked at again at each read. A program that uses files for long doesn't grow: 1,500 rounds level off at 0.1 MB, with and without the VFS.
- **Skyrim for an hour** with 22 mods and a save loaded, hidden, TESTED: no crash, Stroma steady at 18 MB, saves and settings as before. But Skyrim itself grew by about 75 MB a minute, 4.8 to 8.6 GB. It isn't Stroma's: a build that counts what the VFS holds in the game shows 218 KB from the first to the last minute, while the game grows. In the main menu it doesn't grow, with Stroma (2,610 MB) or without (2,614 MB); with a save loaded it does, also with no mods but SKSE, Address Library and Start On Save. So it is the game's own world, SKSE or the graphics driver on a desktop nobody sees; which one wasn't looked for.
- **Starts without Stroma's window** (`stress.py --way outside`), TESTED, ten each: The Witcher 3, Hogwarts Legacy, Cyberpunk 2077 and Skyrim start with their mods 10 of 10 times. Skyrim by the line Stroma puts into Steam's Launch Options, with Stroma open; the others by their exe. The first round had shown 0 of 10, all by the test: the installed Stroma's DLL was in place, which a test's library rightly doesn't replace (its message called that DLL a file that isn't Stroma's: FIXED), and Hogwarts Legacy's starter, which has the game's name, was watched in its place. NOT tried: a click on Play in Steam itself, Skyrim's line while Stroma is closed.
- **The Witcher 3's saves in the view** (`tools/live/saves_witcher.py`), TESTED live, hidden: a save's three files are one row, the mod that is off is named beside it and turned on from its menu, Copy To and Delete take all three. FOUND: with the Recycle Bin off, deleting several stopped after the first; FIXED, one question and all of them gone. In a narrow side bar the note had no room beside the save's name; FIXED.
- **RaceMenu crashes at every end of Skyrim** as it clears up, and Stroma told the player of a crash each time. It says nothing now when the crash log has the game closing already: FIXED.
- `tools/live/savelab.py` and Cyberpunk 2077: the game's user agreement showed only because the test had removed the file beside the saves by which the game knows the player. TESTED: with that file it loads the save. The player has nothing to do.
- **What mods leave in Cyberpunk 2077's saves** ([SAVES.md](SAVES.md)), TESTED with a made-up mod: as in The Witcher 3 and Skyrim, its item and what its script remembers are gone for good after one save without it.

## 2026-12-29, packed files a game update changed, and Skyrim's saves (#139, #128)

- **An update's mark for packed files** (`games/packed_marks.rs`, `GamePlugin::packed_marks`): each start with mods notes a mark of the game's own copy of the packed files they bring; once the build is another one, the mods whose file changed get the warning flag. Only for mods played before the update. Tested on made-up packs; the marks of a real list's 187 files take 0.1 to 0.15 s.
- **What mods leave in Skyrim's saves** ([SAVES.md](SAVES.md)), TESTED with a made-up mod (`tools/live/savelab/skyrim`): its item and what its script remembers are gone after one save without it, for good. The copy Stroma made before that start has both, byte for byte. A menu mod (SkyUI) comes back whole.

## 2026-12-29, copies of saves, what mods leave in them, and the loader (#128, #110)

- **What mods leave in a save** ([SAVES.md](SAVES.md)), The Witcher 3 TESTED: an item of a mod is gone after one save without the mod, and stays gone when the mod is on again. Mods of scripts only leave nothing.
- **So Stroma copies saves** (`library/save_copies.rs`): before a start, those of the five newest saves whose mods are off, gone or another version now, each once, about 20 in all. They are a group in Saves & Settings, with Copy To and Delete. TESTED live, hidden: The Witcher 3 (copied once before the start without the mod, back byte for byte), Skyrim (the view, Copy To by mouse, Delete by key; saves laid in by the test). NOT tried: a save of several files, Play Vanilla, a start from Steam, the other games. Also before Play Vanilla and a start from Steam while Stroma is open; a start from Steam without Stroma copies nothing.
- **Crimson Desert's loader** knows the game's lookups by what they do and no longer by their exact bytes (`loader/src/locate.rs`), so 2.04 is served too.
- **The rehearsal, whole** (`tools/live/gameupdate.py`, 53 mods, TESTED): 2.04 gets its 910 packed files and 19 plugins; with the current version put in its place Stroma asks before the start, again until it is answered, marks a mod whose file the update changed, makes the files anew (121, then 140; 113 the same) and serves 927; the start after it asks nothing; it plays without Stroma too. The user's saves and settings are as before. The current version was seen in its menu, not in a loaded save.
- **One mod kept 2.04 black**: it brings the whole title screen, compiled for the newer version. TESTED: with only that mod no menu, with the 52 others there is one. An update breaks mods the same way the other way round, and nothing marks such a mod (#139).
- The tables of 2.04 have their records' names in another place: they are refused, which is right, and nothing is built for them.
- FOUND: the mark after a game update only sees whole files, not what changed inside the game's packs (#139).

## 2026-12-29, saves remember their mods, and an older Crimson Desert (#128, #110)

- **A save remembers the mods it was made with** (`library/save_notes.rs`, `Save Notes.toml` in the game's library): Stroma notes at a start which mods are on, and which saves came of it. Saves & Settings says what is off, gone, another version or in another order now, and turns the mods on again from the save's menu. The Witcher 3 names its mods in a file beside the save, which counts before the note.
- **A save and its files are one row** (`Item.parts`): copying and deleting take all of them.
- TESTED live, hidden (`tools/live/saves.py`, Skyrim): a note for the run's own save only, a mod off, renamed and in another version, a run that ended while Stroma was closed, the menu. The save was laid in by the test, not written by the game. A start from Steam while Stroma isn't open leaves no note.
- **The update of Crimson Desert, rehearsed** (`tools/live/gameupdate.py`): 2.04 starts with the list and runs, saves as before. FOUND: the loader knows the game's lookup by its exact bytes, which 2.04 compiled differently, so 910 packed files weren't served (Stroma said so). Several tables aren't laid out as known either. The step to the new version is still to run.

## 2026-12-29, Game Output has a page (#130, its end)

- Its row opens a page in the Mod view with Files and Conflicts, as a mod's; the arrows leave it and come back. The window over the list is gone, and with it its own text editor (`TextFiles.svelte`): a text of Game Output opens in a tab, is saved there while the game is closed, and goes on in the mod its file is made into. A deletion says when text that isn't saved goes with it.
- FOUND in the code: a text of Game Output opened from the Explorer couldn't be read, as the core wanted a mod's name. It has a kind of file of its own now (`EditorFile::Output`).
- TESTED live, hidden (`tools/live/output.py`): the row, the arrows, a text changed and saved, Create Mod from Files with that text open. NOT tried: Move Files to Mod with a tab open, a game that writes while the page is open.

## 2026-12-29, one page for a mod and its download, collections, files (#130, phases 3, 4 and 6)

- **One page** (`modcard.svelte.ts`, `ModPage.svelte`): the view Download is gone, a download's page is in the Mod view. An installed one opens its mod's, at Nexus Mods. A click on a download or a collection only selects; a double click or Enter opens; an open page follows the selection. A collection opens in a tab that stays.
- **Files:** a click in the Explorer only selects, and an open text or page follows it. A settings file (Saves & Settings) opens in a tab to edit, a text of Found Files to read; both went to File Explorer before. The core finds a settings file by its name among those the view lists, and doesn't save it while the game runs.
- TESTED live, hidden (`tools/live/download.py`, `files.py`; `page.py`, `conflict.py`, `menus.py` again): mouse, Enter, arrows, Go Back, 960 and 1600 px. The settings file was only read. NOT tried live: saving one, Found Files (the test library has none), a download with a missing file.

## 2026-12-29, a conflict and its two mods (#130, phase 2)

- A conflict that is looked at (Conflicts view, its tab, the page's Conflicts) marks its two mods in the list; the list scrolls only when neither is in sight. The page says who wins and why, with Let the Other Win and Always Win Over... A double click on a mod opens its page from everywhere now, also with the mod list open.
- TESTED live, hidden (`tools/live/conflict.py`), at 1600 and 1280 px, there and back. The conflicts are read again after Let the Other Win: 9 s in an unoptimised build, until then its button is off. NOT measured in an optimised one.
- The test program ended with 0xC0000005 while conflicts were read, in the sixth of 25 rounds. On the E-cores 50 rounds were clean, and only safe code runs there: this PC's known fault, not Stroma's. Live runs go on the E-cores.
- Parity checks after both phases: side bar and tabs measure as VS Code's. `layout_bg` and `contextmenus_bg` ran, their numbers were not gone through one by one. NOT done: `modlist_bg` (needs a profile of its own).

## 2026-12-29, a mod's page beside the list (#130, phase 1)

- A double click or Enter opens the page in the Mod view, not a window over the list; the arrows go on and the page follows. Ctrl+Enter opens it large with Previous and Next, Escape goes back; in a window without room for both it opens large by itself. Game Output keeps its window until the end of #130.
- The Text Files tab is gone: a text opens in an editor tab from Files. In a narrow list Notes gives way first, then Priority; the user's choice of columns stays as it is.
- Files just written (downloads, unpacked archives, backups, copied profiles) wait for a virus scanner that holds them. CODE-INSPECTED, not reproduced.
- Checked: lint, 592 interface tests, the core's tests. TESTED live, hidden (`tools/live/page.py`, `menus.py`): mouse and keyboard, 960 to 1600 px, notes kept, pictures up to 2560. NOT tried: a screen reader, a game that starts while the page is open, dragging files into the page.

## 2026-12-29, no window, the Mod view at its files, and the plan for #130 (#138, #130)

- **Windows refuses the window (#138):** Stroma asks up to ten times in five seconds, then says so and ends, instead of running on unseen. TESTED live, hidden (`tools/live/nowindow.py`): the WebView2 folder held by a second Stroma and let go, and held for good. The refusal of 12-28 itself didn't come again, so its cause is INFERRED.
- **The Mod view failed when another mod was picked at its files.** Fixed, with a test; TESTED live with all four tabs, twelve picks. Errors of the interface are in the log now.
- **#130:** what a click, a double click and Enter do on each kind of row was tried in the app (`tools/live/gestures.py`); findings and plan are in the issue. A trial for the pictures stays on the PC and isn't for `main`.
- A live test with user data in which no version ran before adds the libraries it finds on the drives: the new test did so at first. Only a library's mod index, which Stroma makes again itself, was written. `Live` refuses such data now.

## 2026-12-29, names, menus and cards (#129)

- **One name for each thing**, a mod's menu in groups (16 entries, was 24), the same submenus wherever a mod has a menu. The palette finds the old names (`Command.also`).
- **Lists to tick or choose from are cards** (`lib/picks.svelte.ts`, `PickCard.svelte`, on `Dialog.svelte`); the box at the top only finds things and goes there. Its multi-select is gone. What stays in the box, and why: `docs/VSCODE-PARITY.md`, Quick input.
- **New Mod... and Rename... in the Mod view are typed in place** (`ModList.newRow`, `ModWindow.renameTitle`).
- Faults found on the way: Show Updates... with several games did nothing after the pick; the Mod view lost the keyboard for a moment when its mod was renamed; Ctrl+A in a card did nothing useful with Caps Lock on.
- TESTED live, hidden (`tools/live/menus.py`, `cards.py`, `questions.py`): mouse and keyboard, 0 ticked to 313 rows, a very long name, a narrow window, light and high contrast themes, a link that arrives while something is typed. The updates in it are made up by the test.
- NOT tried: a real update of several mods from the card, a screen reader, a collection's optional mods and another manager's profiles on their cards in the running app (unit tests only), a game that starts while a card is open.

## 2026-12-29, many starts, the faulty mod, and The Witcher 3's merges (#126, #116, #123, #124)

- **Many starts** (`tools/live/stress.py`, the released 0.65.0, hidden, on a busy PC). "With mods": a real list, or for Skyrim the test one; "ended hard": the game's process is killed instead of closed. After each round the profiles, saves, settings and Game Output were as before.

  | Game            | With mods | Without  | Ended hard | First window, half within (with mods) |
  | --------------- | --------- | -------- | ---------- | ------------------------------------- |
  | Crimson Desert  | 10 of 10  | 10 of 10 | 10 of 10   | 3 s                                   |
  | Cyberpunk 2077  | 10 of 10  | 10 of 10 | 10 of 10   | 19 s                                  |
  | Hogwarts Legacy | 10 of 10  | 10 of 10 | 10 of 10   | 10 s                                  |
  | The Witcher     | 10 of 10  | 10 of 10 | 10 of 10   | 3 s                                   |
  | The Witcher 3   | 10 of 10  | 10 of 10 | 10 of 10   | 8 s                                   |
  | Skyrim          | 10 of 10  | 10 of 10 | 10 of 10   | 1 s                                   |

  Stroma's open handles don't grow over a round. Only starts from Stroma: from Steam and the exe are still to do. Before Skyrim's round without mods, Stroma itself once got no window from Windows and ran on invisibly (#138).

- **Rough handling** (`tools/live/rough.py`, Skyrim and The Witcher 3, a build of `main`): Play pressed twice, two games at once, Stroma ended hard while a game runs and at five moments while it prepares one, a mod switched right before the start. TESTED: only what was asked for runs, the next start works, lists and saves are as before.
- FOUND by it and fixed: with two copies of Stroma for one game, a launch was refused over "a file that isn't Stroma's", which was the other's DLL. A launch takes it over now, a start of Stroma still doesn't.
- **Find the Faulty Mod...** (#116; `library/fault_search.rs`, `tools/live/faulty.py`): TESTED with the real Skyrim, 24 mods and one made up that ends the game at its start: named after 5 starts, the list and saves untouched meanwhile, Turn Off works. It named the mod that builds on the made-up one, which is right: Skyrim leaves out a plugin whose master is missing and crashes at the one that needs it. NOT tried: another game, a problem two mods only cause together.
- **Merged scripts** (#123): the cases of the issue are tests, in both orders. TESTED: 2,140 merges of 191 real scripts, no wrong one of the known kinds left; the whole list of 28 mods (221 scripts) compiled by the game without an error of the merges. A new contradiction is told once at a start, with the way to it. Not covered: a call from another script that no longer fits, and a value given on the line that declares a variable.
- **Loose settings and menus** (#124; `witcher3/src/loose.rs`): `.ini` by section and name, `.xml` as the tables. TESTED in the running game with two mods that change one line each in `rendering.ini` and `hud.xml`: it opens the two files as put together. NOT seen: the values' effect on the screen. One mod's `.xml` alone still counts whole.
- Learned: a mod list whose scripts don't compile makes The Witcher 3 turn mods off one after another by the alphabet, Stroma's merged ones too, until it shows an error that has nothing to do with the first one. The first is found with all scripts laid into `content0` for a run without mods.

## 2026-12-28, Skyrim 1.5.97 and the outdated sign (#116)

- **Skyrim 1.5.97 didn't work with Stroma at all**, found with a whole copy of it. Its exe has its version only as text, so Stroma took it for 1.0.0 and called fitting mods misfits. And Steam's DRM wrapper refused the exe ("Application load error 3:0000065432"), as the import-table launch left its header changed. `StromaVFS.dll` puts the header back as it starts now (`inject::put_back`); the wrapper's check is untouched and passes. Both have tests that failed before.
- TESTED live, hidden: 1.5.97 with SKSE for 1.7.104 in the list: the question names it, its button installs SKSE 2.0.20, the game reaches its menu with SKSE, Crash Logger and SkyUI. Again with 1.7.104 (a save loaded) and with BodySlide.
- RaceMenu 0.5.0.0-beta stops 1.5.97 with "failed to open address library file", also without Stroma. Nothing in the file says so beforehand.
- **What a tool made is marked once its mods changed** (`library/made_with.rs`). TESTED live with BodySlide (noted, marked, dismissed, run again) and TexGen (noted). NOT tried live: DynDOLOD, Pandora, Nemesis.
- NOT tried: 1.6.1170. Steam refuses its program to an account that owns the game; its other files can be had.
- `tools/live`: a run ends at once when another program has the debugging port, and closes the program it started also when that was started by its path in a second working copy.

## 2026-12-28, questions as cards (#109)

- Everything Stroma asks in its window is a card of its own (`lib/questions.svelte.ts`, `question.rs`), one at a time; `Dialog.svelte` has the look, so the install dialog, the installer's steps, Sort Files and conflict rules changed with it. Windows' dialog stays where there is no window, and when the page doesn't take a question within 5 s. Enter is Cancel where a yes can't be taken back. On the way: the question at a start from Steam had two Cancel buttons, a library opened at the start asked on the window's thread, and the dialogs had Windows' scrollbar. TESTED live, hidden: `questions.py` (new: margins measured, keys, two at once, over the install dialog, closing minimized, three other themes, a narrow window, Windows' dialog instead) and `gamefolder.py`. NOT tried: a screen reader, the anti-cheat warning, the taskbar button lighting up on the real screen.

## 2026-12-28, releases built by GitHub, and the repo pass (#27, #119, #120)

- TESTED with a trial build of `main` (10 minutes): `release.py` takes GitHub's files and refuses the same file from another ref or commit, with one byte changed, or built on a PC. Signed from there, the published 0.64.0 updated itself to it from `stroma-update-0.65.0.bin`, nothing lost. NOT tried: `--github` with a real tag (its checks of the tag, and finding the run), which is the next release.
- CONTRIBUTING is for people from outside now, the rules for daily work are `docs/RULES.md`. `docs/ADD-A-GAME.md` was followed with a made-up game up to the test; not with a real one.
- 160 releases have their notes in a dropdown, all with their files, 0.65.0 still the newest; the notes as they were are in `testing/backups/release-notes`. Eleven merged branches are gone from GitHub (their last commits: #120); `docs/guide` and `feat/nexus-pages` hold commits of their own and stay.

## 2026-12-28, the Nexus Mods tab without the daily scan (#108, #134)

- The tab asks Nexus Mods for the page it shows (80 mods); the download history is Stroma's own file per account and game, from one read that is started by hand. What 0.65 kept is taken over.
- What Nexus Mods can and can't answer (TESTED against its API): name and author can be searched, the summary can't; there is no order by last download; a list of certain mods goes through their `id` (game number and mod number in one), as `modId` is refused inside a group; at most 80 a request.
- TESTED live, hidden, by `tools/live/nexustab.py`, which counts the requests in the log: opening the tab, a page further, a search, an order: one each; back and a cleared search: none; a whole and a half list from before; stopped and gone on; the day after no read.
- Found by counting: after a start the lists of the account were asked for up to five times (an effect took a renewed account for another one, and readers didn't share a read), and each card list was read twice (its first cards were reported before it was measured). Both fixed.
- NOT tried in the running app: signed out and a second account (it would end the user's sign-in; there are tests for both), a download during the read, all of Skyrim's mods.

## 2026-12-28, the VFS under Skyrim's other tools (#116)

Each fault below was found by a real tool, has a test of its own, and was tried again with that tool, hidden.

- **Into the real game folder** (also in 0.64.0): what a program made elsewhere and then moved or linked into the game's folder landed there. Wrye Bash makes its patch that way. It goes to Game Output now.
- **Programs that programs start:** a tool's helpers got no mods (DynDOLOD's LODGen); nor did any program of the other kind (32-bit under 64-bit, the other way round); programs of .NET Framework crashed or got none; a program only a mod has couldn't be started by its place in the game's folder; and nobody saw what another program of the session made after it had started. The last three together stopped Nemesis. Its "Launch" now ends with "Behavior generation complete".
- **`GetFileInformationByName`** (Windows 11 24H2, Python's `os.path.exists`) went past the VFS.
- TESTED: TexGen and DynDOLOD twice (5,169 files; the second time without its question about an old plugin), SSEEdit's quick clean, Wrye Bash, Nemesis with Pandora off (with both on Nemesis stops at Pandora's patches, without Stroma too), Synthesis only started and closed. Load test: 665,856 lookups while 77,745 files were written, no miss.
- OBSERVED once each, not again: TexGen's first run failed with "Can not create path."; DynDOLOD called its LODGen by a wrong path in 1 of 43 starts (INFERRED: its own threads).
- A crash was made on purpose with Crash Logger 1.29.5 in place: Stroma names the mod. The dependency alert for `glib` is about Tauri on Linux, not the Windows program.

## 2026-12-28, whole runs of Skyrim's tools (#116)

- TESTED through Stroma, hidden, with the real programs, CBBE, XPMSSE and RaceMenu on 1.7.104: **LOOT** 0.29.2 (`--auto-sort`) puts a shuffled order right and the profile takes it over with Undo; **Pandora** 5.0.0-beta and **BodySlide** 6.2.0 (422 outfits) write only into the output mods made for them, also the second time. The game's folder, the mods and the settings beside the saves stayed as they were.
- TESTED: Skyrim plays with their output, a new game (the cart's people move) and a save of 2018 loaded from the profile's own saves. Keys don't reach it on a hidden desktop; the mod Start On Save (Nexus 50054) loads a save or begins a game by itself, `bAlwaysActive=1` keeps it running.
- Fixed: `--game-path` stops LOOT the very first time it runs on a PC (it replaces a stored setting, and there is none yet).
- Added: **New Mod...**, as the guide told people to make an empty mod and Stroma couldn't; **Choose Output Mod...** offers one named after the tool, and a launch no longer says that one is empty.
- The first time, LOOT shows its tips and BodySlide asks for the game: one click each, the right folder is found already.

## 2026-12-28, code review before 0.64.0

- Seven findings on what is new since 0.63.0, six fixed: Play Anyway after a page without a fitting file asked again; a tool from an import lost its folder when the mod was renamed or the library moved (`%MODS%` in arguments now); a cancelled import made a profile twice the next time; a tool whose program or start folder was in Mod Organizer 2's own folders came along; a profile's own settings from before had no `SkyrimCustom.ini` (it shares yours then: `optional` in the game's file); a damaged LOOT list on the disk was never fetched again.
- The seventh was wrong: LOOT's documentation says that the version of a missing file is never what a condition asks for.

## 2026-12-28, the same 1,000 mods in Mod Organizer 2 (#116)

- MEASURED with Mod Organizer 2.5.2 (its own portable copy in `testing/`) and the made-up list of 1,000 mods, by one program that walks the game's folder in both and reads every made-up file, which holds its mod's name.
- Of 89,419 files, not one has another winner or size. Only there: a mod's `meta.ini` in `Data`, and SKSE in `Data\Root`, which Stroma puts beside the game's exe. All 688 plugins are in the same order.
- The program starts after 6.2 s there and after 4.1 s here (2.6 s the second time); walking the folder takes it 7.7 s there and 1.9 s here, reading 74,810 files 3.7 and 3.2 s. One or two runs each: an impression, no benchmark, and not for a public comparison.
- NOT tried: a real list of that size, a list with hidden files (`.mohidden`), files packed in archives (the game decides those by the plugins' order, which is the same).

## 2026-12-28, LOOT's messages in the Plugins view (#116)

- `loot/`: reads LOOT's masterlist (CC0; its branch v0.29 is named in `skyrimse.toml`) with code of Stroma's own, written from the documentation. All 1,675 conditions in the list of 12-28 are understood; a message whose condition isn't, isn't shown.
- Fetched when the Plugins view or the tab shows, at most once a day, and only when it changed (ETag); kept in `Tools\LOOT`. A newer list that can't be read never replaces the one there.
- Left out on purpose: the order (LOOT sorts, as a tool), remarks on the versions of the game and SKSE (Stroma tells those), and that most of the game's own files aren't clean (OBSERVED: about 50 of the 80 of 1.7.104). An "ignore this message" isn't there.
- FOUND and fixed: a side bar view of its own never counted as showing, so Undo was off in the Plugins view beside another tab.
- TESTED in the real window, hidden, with made-up plugins under names the list knows: a clash, two missing requirements, one not cleaned (by checksum); mark, tooltip, menu, tab, links, a restart with the tab open, offline with and without a list. NOT tried: a real long list of mods, a screen reader.

## 2026-12-28, SKSE and Address Library for the installed version (#116)

- The question before the start has a button beside each: **Switch On** for one the profile has, else **Install** for the file of the installed version, in place of a wrong one. A free account's opens its page at that file. A mod that needs SKSE brings that file along too.
- FOUND and fixed: an update of SKSE was the newest file, also for a game kept on 1.6.1170, where it would have switched every SKSE mod off. Pages whose files go by the game's version are named in `skyrimse.toml`; which file is whose is told from the pages' own texts (`skse.rs`, checked against both pages as they were on 12-28).
- TESTED in the real window and game, hidden: nothing there, both installed, Skyrim 1.7.104 ran with SKSE and Engine Fixes; an SKSE for 1.6.1170 replaced and an Address Library switched on, the same. NOT tried: a free account, a page without a file for the version, an older Skyrim installed, a start from Home with another game open (only in tests, or not at all).

## 2026-12-28, plugins of another version of the game (#116), Home (#117)

- A plugin's header is read for its form version (43: the old Skyrim's, a warning, told once at a launch) and its own version (1.71: only from 1.6.1130 on or with Backported Extended ESL Support, told at each launch). Which numbers count is in `skyrimse.toml`.
- OBSERVED: the 80 plugins of Skyrim 1.7.104 are form 44; 65 have header 1.70, 15 have 1.71.
- TESTED in the real window and game, hidden: a form 43 plugin is marked in the Plugins view, the first launch says so, the second doesn't. NOT tried in a real game: the 1.71 header on an older Skyrim (only in a test with a made-up version).
- Home names all games Stroma starts, from the plugins themselves.

## 2026-12-28, the import's report (#116)

- One message at the end instead of up to six, and a tab with what needs a look, what didn't come along and what did; kept in the game's `Generated\Import.toml`, so it opens again later and after a restart. Mods listed there without their files were left out in silence before; now they are named.
- TESTED in the real window, hidden, with a made-up instance: the message, the tab, its links to a mod, a profile, the mod list, the command, a restart. NOT tried: Vortex's side in the window, and a stopped import.

## 2026-12-28, Skyrim at size (#116)

- MEASURED with 1,000 made-up mods (83,556 files, 607 plugins) and three real ones: the import from Mod Organizer 2 takes 211 s, the window with its list about 1.2 s, scrolling 8 ms a frame (worst 14), a mod switched on or off 0.3 to 0.7 s,
  memory 320 MB after the start and up to 600 with every view opened. Reading all mods' files went from 6.5 to 1.5 s: the game's folders are read once, the mods' several at a time. The index stayed the same for six libraries.
- MEASURED: a launch with 700 of them takes 3.1 s until the game is started; the very first one 10 s, as the game's own files are compared with Steam's record once.
- OBSERVED: Skyrim 1.7.104 never shows its main menu's entries with too many loose files; here between 56,650 and 56,961 beside the game's own. It is the game: a copy of it with the same files really in its folder, without Stroma, does the same,
  also with the files in only seven folders. 31,361 are fine. UNKNOWN: whether real files, Engine Fixes or another version of the game move that number, so Stroma says nothing about it.
- `tools/live/game.py` says how long the launch took and keeps the record of the game's checked files, so a run doesn't read the whole game again.
- NOT tried: a real list of that size, and playing with one.

## 2026-12-28, Hogwarts Legacy (#114)

- Built: the crate `hogwarts` (packed mods, their order and inner numbers, script mods for either UE4SS, blueprint mods, settings files put together into `UserEngine.ini` and the like in a pack of Stroma's own), the mods in the game's own
  folder in the mod list with their source (`library/from_game.rs`), moving them to Stroma and back.
- TESTED in the running game, hidden: two mods' `Engine.ini` and an `Input.ini` reach the game and the user's own files stay as they are; a start outside Stroma plays the mods; UE4SS works as a mod in Stroma, from both kinds of start.
  Six settings mods from Nexus Mods install where they belong. `tools/live/gamefolder.py` plays the window's part on a made-up game.
- Learned: the game loads neither pdh, powrprof nor dbghelp from its folder at its start, so its folder DLL is `wtsapi32.dll`. UE4SS puts its start off with a queued call (`QueueUserAPC`), which `vfs-hook/src/asi.rs` now lets run.
- TESTED with the user's list, hidden: the game runs to its first page with all mods; saves and settings unchanged. That page comes with the game's own saves folder too. Not tried: a loaded save.
- A test pressed its way past the game's licence agreement in a profile's copy: keys are only pressed on pages that were looked at before (`tools/live/README.md`).
- Known limits: the user's own `Engine.ini` wins over the mods' (in the guide); a loose `DefaultInput.ini` wins over one inside another mod's pack; of several `PhoenixShipData.sqlite` one counts; ReShade and the like in the game's folder
  aren't listed as mods.
- `/code-review`: 16 findings, all fixed, with tests where something could be lost. Not tried: moving mods while another program holds one of their files.
- FOUND by the live tests: Cyberpunk 2077 ran without its mods in most starts, and `game.py` still said GOOD. Windows took its own `powrprof.dll` (docs/VFS.md, The folder DLL). `hid.dll` since; five of five starts have the mods, and
  the tool looks for Stroma in the game.

## 2026-12-28, the repository's security checks

- On by the user's wish: secret scanning with push protection (a push with a key in it is refused: take it out of the commit), Dependabot's alerts (no pull requests), CodeQL (its first results are being gone through), private vulnerability
  reports. Their badges on the front page are fixed pictures: one that is turned off takes its badge along.
- `tools/live/game.py --anyway`: a test plays past the question about files in the game's folder, and the user's own answer stays open.

## 2026-12-28, The Witcher 3 (#113)

- Built: the crate `witcher3` (what goes where, load order, merged scripts, keys and menus, bundles, old scripts carried to the installed version); the import brings the game's own mod order and a profile's settings.
- TESTED: 82 merges of the real mods' scripts, 68 without a contradiction, all with even braces. Import: 141 mods in 62 s, nothing to fix; the order of the 109 folders is the one the game had.
- TESTED in the running game, hidden, 100 s, with the whole list: main menu, version 5.02; profiles, saves and settings unchanged after it.
- Learned: the game takes a mod whose scripts don't compile out of its list by itself and tries again; it names the mod, not the reason. The December update removed `W3ThrallBoulderProjectile`, and one mod changes it by annotations. Stroma
  finds that now, and of the 141 only that one.
- TESTED, hidden: the last save (a copy, cloud saves off in the test's own settings) loads with the whole list, and the mods' additions show in the inventory. The same with Script Merger's result switched off, so with Stroma's own merges
  alone: 12 scripts of 2 to 3 mods each, no contradiction. `game.py` got `--own-saves`, `--setting` and `--off`.
- The game reads its keys past window messages: a test presses nothing in it. A small script in `--files` does it from inside (`testing/data/w3test`).
- Built: lines that mods want in `input.settings` and `dx12user.settings` (`mod_settings.rs`). TESTED with two made for it: the running game keeps them when it writes the files anew. The list's own were there already.
- What a launch tells is split: what couldn't be used (each time), and what is only good to know (once, `Told.toml`).
- Conflicts in the window with the 141 mods: 0.24 s, 0.7 s where all is merged anew; a model's buffers no longer show beside it.
- The game was updated after Script Merger's result was made: without carrying the scripts over, the list doesn't compile.

- Tables (`.xml`, `.csv`) in bundles are merged line by line into a bundle of Stroma's own. TESTED in the running game with three mods made for it: the values of two mods in one table both count, and of a line both change the lower
  mod's does. Learned: a bundle counts only with a `metadata.store` beside it; of texts with one number the first folder's is used.
- TESTED with 191 scripts of mods from Nexus Mods in 2140 pairs: 678 without a contradiction, none broken. Old mods, carried to the installed version and compiled by the game itself: most of 21 without an error. Not Stroma's to mend: W3EE (a
  name that is a keyword now), one that needs the Script Extender, one into which its author merged others.
- `/code-review`: 14 findings, all fixed, most with a test. What mattered most: changes outside functions were lost where functions were put together whole; a bundle another program held open counted as empty; a mod's lines were put back into
  a settings file that the user had taken them out of; the user's own entries in `mods.settings` were dropped.
- FOUND before the release: the guide said mods play at a start from Steam, but the game had no folder DLL. It has one now (`powrprof.dll`). TESTED, hidden:
  the exe started without Stroma plays the list of 141 mods, and nothing stays in the game's folder afterwards (`game.py --outside`).
- TESTED: 26 other mods from Nexus Mods at once, on Stroma's merges alone; the save and the inventory load. Before that two mods took the whole list down: one needs the Script Extender, one is a patch for a mod that wasn't there. The game
  only says so at the end, about others. Stroma names both before the start now (`natives.rs`, `scripts::unfit`).
- The picture of the supported games is made by `tools/media/supported_games.py`.

## 2026-12-27, the review before the release

- `/code-review` over everything since 0.60.0: 12 findings, all fixed, each of the program's with a test. The ones that mattered most: an outdated prefab was named as left out and still given to the game; a deletion whose test
  asked for nothing took out every record; an add-on counted its mod as there when that was left out itself or its folder gone; byte patches on a sound bank were lost when a sound was fitted into it.
- A live test that is cut short marks its backup, and the next run doesn't overwrite it (`game.py`, `dmm.py`).
- Limit, on purpose: what only some of a pack's modules need of other mods isn't asked for.

## 2026-12-27, old looks, models and sounds seen in the running game (#111)

- **Correction:** until now `tools/live/game.py` did _not_ start Crimson Desert on the hidden desktop: Steam started it, on the user's own. Found by looking at every desktop during a run. Stroma now starts the game
  itself when a live test asks for it (`STROMA_LIVE_HIDDEN`, `launch.rs`), checked the same way; a game Steam starts is ended at once. The results of the earlier runs hold, only "hidden" was wrong.
- `game.py --at <seconds>=<key>|picture|level`: keys as window messages, pictures of the game's window, how loud it is. E at the title loads the last save, from the test profile's copy.
- TESTED, each beside a run without the mod, one save, with files made from the game's own under names from before 2.04: a look (its body and head sizes show; hair and head are what the save chose at the barber), a skin
  texture, a model with its `.pac_xml`. All three show.
- Sounds OBSERVED by level, not heard: with the shared banks emptied under `soundcommon` the game reads 20 to 24 of them and the scene is quieter (0.006 on average, 0.009 to 0.018 without). Streamed sounds weren't played there: untested.
- One of nine runs hung at the game's start, before its window came, with the old look on; the same run again went through, and so did the others with it. Cause unknown.
- Head patches: Nexus Mods can be searched for the files inside uploads. No file of the game's mods is named like one, and the head and face mods (208) hold only kinds Stroma knows. The form stays unknown.
- Profiles and saves compared after each run: unchanged.

## 2026-12-27, mods made for an older version of the game (#111)

- Built `older.rs`: looks from before 2.04, textures named in `.pac_xml`, prefabs that name renamed files, and render passes. `Places` follows every renamed file, also where its folders were renamed, and `sound` to `soundcommon`; the old name is served too.
- TESTED in the running game (45 s, everything put back): it ends while loading with a `Define` changed, added or gone, and with a switch added or changed in more than its `Default`. It bears other defaults, changes in
  `shaderdefines.xml`, passes added or gone and switches gone. A real graphics mod (Nexus 602) ends it; with only its settings taken over the game runs.
- Looks: three face mods from before 2.04 come out with the names, brows and lashes, or for one head nobody in the game has those of the character, that their authors' own updates have. Compared with DMM 5.6.5. Seen in the running game: the entry above.
- Textures: DMM and Stroma do the same with nine forms of one (`testing/data/textures`), since `textures.rs` clears lengths in the header that aren't the file's. Plugins packed with the whole game folder: `without_the_games`.
- All 67 installed mods made with it: only one changes, two textures of a dragon that were missing.
- `tools/live`: runs wait for each other now (two at once ended each other's programs), `game.py --files`, and `dmm.py` leaves no browser behind.

## 2026-12-27, where the names of table fields come from (#111)

- Every early name for characters, shop rows and drops checked again: against real mods' rows beside the game's own, and with 53 small test mods in DMM 5.6.5 and in Stroma, a value of its own under each
  name. TESTED: the same field and the same bytes in both for every one, no name was wrong. Only comments and documents changed. Not tried in the running game.

## 2026-12-27, attack and action files taken out again (#111)

- Changes to `.paac` and `.paatt` by a field JSON (`5dd5528`, in no release) are taken out: their field names came from the documents of DMM's parser, which are no source any more. It comes back once the
  game, a mod or another free source gives them.

## 2026-12-27, voice and sound mods (#111)

- Built (`sounds.rs`): the game's sound banks say how long each sound is and have some of them inside, so a mod's sound of another length was cut short or silent. The banks that name one are made anew.
  The rules are from the game's own files, where they hold for all 3450 banks and every sound in them; what mattered wasn't written down anywhere we may read.
- TESTED against DMM 5.6.5: nine probes and three real mods (Female Kliff Voice in English, its shout mute for all languages, Kliff Female Voice Chinese). Every bank DMM makes for a language's own sounds is
  the same, byte for byte (308). Different on purpose: Stroma also fits the shared banks, a sound's beginning in a bank, and sounds inside one; DMM leaves those, or gives a sound inside a bank a length that isn't true.
- Takes under a second for a mod with 2752 files. Not heard in the running game.
- Shared by all languages and put into one language's folder, a sound inside a bank isn't found: no mod does that.

## 2026-12-27, action package lists of two mods (#111)

- Built (`packages.rs`): `characteractionpackagedescription.paacdesc` is read as a document, so whole copies of it are merged and compared as those of XML files are. TESTED: the game's own list is read to
  the last byte; two mods made for it, against DMM 5.6.5. Not seen in the running game.

## 2026-12-27, lists, looks and typed changes in XML files (#111)

- 26 small mods in DMM 5.6.5. Its copy of the game lacked the characters' archives, so it took their files for missing: `dmm.py --setup` now adds eight of them, and what else a copy lacks.
- Built: `Doc::recount`, the real number in a list after any change to it, which the Conflicts view doesn't take for a contradiction. TESTED: two whole copies come out as in DMM. The rest was there already.
- Left different on purpose: `docs/CRIMSON-DESERT-FORMATS.md`. Not seen in the running game.

## 2026-12-27, shops (#111)

- All 756 shops of the game were read for what they have in common; 28 small mods in DMM 5.6.5 showed what it does with stock replaced, added, twice, one of a kind, or of the DLC.
- Built (`tables/shops.rs`): every shop that changed is made as the game has its own. New: one of a kind in one shop only, and a shop with goods of the DLC is in its table too.
- TESTED against DMM: the DLC's table byte for byte the same in the first set of mods. Left different on purpose: the numbers saves know rows by are never given twice (DMM does), and a second shop keeps
  the one-of-a-kind item as an ordinary one (DMM takes it out). Not seen in the running game.

## 2026-12-27, byte patches in older forms (#111)

- 37 small mods in DMM 5.6.5, each on a page of its own: `preset_group` uses the first of a group in the whole file, `{file, offset, original, patched}` works inside `patches` only, inserts, places
  counted from a record and patches of another length aren't used at all.
- Built: the first two, a message for the outdated ones, and `dmm_always_on` files stay out of the alternatives. TESTED: every form DMM uses comes out the same in Stroma.
- Left different on purpose: where one patch doesn't fit, DMM drops all of the mod's changes to that file; Stroma makes the others and says so.

## 2026-12-27, what mods say about other mods (#111)

- 25 pairs of small mods in DMM 5.6.5 showed what `requires`, `after`, `before`, `priority`, `conflicts_with` and `conflict_override` do there (`docs/CRIMSON-DESERT-FORMATS.md` has each).
- Built (`library/relations.rs`): an add-on is left out without its mod, also what needs that add-on in turn; a new mod goes where the authors want it; the mod list warns about the order and about two mods that
  don't work together, and the mod's menu has Switch On, Switch Off, Move Below, Move Above and Ignore Requirements.
- Stroma never changes the order by itself after the install: what the list shows is what the game gets.
- Mods installed before have to be installed again for it, as `Mod.toml` gets it at the install.
- TESTED in the window with mouse and keyboard (`tools/live/relations.py`, 16 checks): the marks, the menu's fixes, undo, Ignore, the place of a new mod.

## 2026-12-27, changes to the interface's pages (#111)

- Built: `.html.patch` and `.thtml.patch` (`pages.rs`), changes in a `mod.json`, `manifest.json` or `modinfo.json`, JSON with missing commas. DMM's notes give no syntax for page patches; it was found with small
  mods in DMM 5.6.5 (`at`, `into` or `find="#..."` name an element's id).
- TESTED: a patch with five changes for each of the 11557 ids on the game's pages, in DMM and in Stroma: 177 of 204 pages the same byte for byte, the others differ only where DMM changes elements that are commented
  out, writes a second `css` or puts something into an `<input>`. Not seen in the running game.
- Found on the way: `requires`, which two mods at hand use, was missing in the list. It is next, with `load_order`.

## 2026-12-27, the last forms of table changes, from mods made for it (#50)

- No mod at hand uses them, so small ones were made (the user's idea) and mounted in DMM 5.6.5 on a copy of the game, watched from outside only (`tools/live/dmm.py`).
- Built from what it did: `list_set`, `list_remove`, `list_merge` by a `merge_key`, `delete_record`, `requires_dlc`, and `$eq $ne $gte $lt $lte` in `where`. A record one mod takes out and
  another changes is in the Conflicts view.
- TESTED: with every one of these mods, Stroma's tables are DMM's, record for record, but for what differs on purpose: an item with missing values is refused (DMM writes 0), and so is a
  `merge_key` the items don't have; `list_merge` doesn't add a plain value twice; `value` counts as `new` in `list_set`; `delete_record` works by the name alone; a copy of a record that is
  gone leaves out that copy, not the whole table; new records are put in the DLC's part too.
- Real mods come out as before, byte for byte, with the same notes and conflicts: 56 one by one, and all at hand in 8 lists of up to 20 (554 files).
- DMM ignores `signature` in byte patches, as Stroma does, and refuses `insert` and patches counted from a record.
- Closed too early (the user): DMM does much more with mods than change tables, and mods at hand use some of it. The rest is #111.
- Not covered: `requires_dlc` in a mod's separate `modinfo.json` (only the changes' own file is asked), and fields only DMM has names for (`raw_12`). Not seen in the running game.

## 2026-12-27, one place for live tests

- `tools/live` (its README says how): the update test for releases, a real game in a test profile, and what both share. Their data, runs, backups and copies of games are in `testing/`, which isn't
  committed. Before, they lay in temporary folders and on a drive's root (the user pointed it out).
- Both put back what they change and end what they started, also when cut short. TESTED: 0.59.1 to 0.60.0 three times. `game.py` ran Crimson Desert for 30 s with
  0.60.0 while the user played another game: 927 packed files and 19 plugins mounted, nothing failed, profiles, saves and Game Output as before.
- Not moved: scripts written for single features. The runner for comparisons with DMM is `tools/live/dmm.py`, its copies are in `testing/games`.

## 2026-12-27, the run in the game and the second review, before 0.60.0

- TESTED in the game (a test profile that is gone again): 75 s with all mods, 939 packed files and 20 plugins, nothing failed. Loading Screen Character Idle finds its folder and
  swaps its scenes (#79), its files and the game's stay as they were, and so do the saves and the other profiles. No mod there has a whole copy of a table or names a dropped condition:
  #107 and #98 are compared on the game's files only, not seen in the running game.
- The review of #107's repairs and of #98 found ten faults, all repaired. Most were in the order of the mods. It is one per mod now, its parts after its own files; a rule for a file counts over one
  for the mods; each file of texts (with its DLCs') has its own order, so a rule for one leaves the others alone. The Conflicts view names the file a clash is in, and the rule that decides it
  also where the other side is a partial file. Also: two DLCs' records over one of the game's are no clash and keep a new name another mod gave it, a patch that doesn't fit the copy
  used whole is told, and dropped conditions are made from the game's own, not from ones a mod changed.
- Known: where one mod changes a record in the game's part of a table and another in the DLC's, and a rule for the one file decides, the Conflicts view says the mod list does.
- Checked again: DMM's results as before, byte for byte.

## 2026-12-27, conditions the game removed (#98)

- The user said yes to a short list of what the old numbers meant, in our own words (`plugins/crimson-desert/src/tables/gone.rs`). It has 14, not about 50: the earlier count had taken in
  numbers from DMM's own data; of those none is used. These 14 are all that 203 mod files and mods at hand ask for.
- A condition is made from one the player's game has of the same kind, with the other entry. TESTED on the game's files: all 190 conditions of these two kinds that today's game has come out
  byte for byte, and the 14 entries exist under the names they had. The twelve mod files that were refused changes for this are complete now, and their tables read in the game's own reader.
- Not tried in the running game.

## 2026-12-27, whole copies of tables come together (#107)

- What a mod's copy of a table or of a file of texts has otherwise than the game's is made in the game's own, field by field and in the order of the list, together with the changes in DMM's
  newer form (`plugins/crimson-desert/src/tables/copies.rs`). One mod's copy alone goes the same way, so a copy for an older game version is found out, left out and said.
- Unlike DMM: two mods with different new records under one key lose only the second's record and what names it, not the whole second mod. Each is named in the message at the start (the user:
  it is better to know what is going on). New records go in the DLC's part of the table too, as those of the newer form always did.
- When the game's own table can't be read (a game update Stroma doesn't know yet), the last mod's copy is used whole, as before, and the others are named.
- The Conflicts view shows the entry and the field two mods disagree on, or the text, instead of the whole file. It takes about 0.4 s and is kept until one of the files changes.
- TESTED on the real game files, without starting the game, against what DMM 5.6.5 made of the same mods: nine sets of item tables and texts in both orders. Every record both have is the same
  byte for byte, but for the set with the clash above; all texts are the same. Also tried: a refused new item that the mod's shop sells, and a table brought without its header.
- The review found seven faults, all repaired, each with a test but the rule in the fallback: the mods had no common order over a table's files (its DLC part, patches, the user's rules), a
  DLC's wording kept the first mod's, a shop put together from two mods wasn't counted again, a record a DLC copy adds over the game's was dropped, amounts
  elsewhere were taken for a refused low number, and a rule for a file didn't count where the copies can't be put together. The sets above were compared again after it, with the same result.
- Not tried: such a table in the running game, a rule for one in the Conflicts view, and a real mod of this kind (none is installed; the sets were made for the test).

## 2026-12-27, script mods find their own folder (#79)

- A mod whose `.asi` names a folder with its pack group's number gets one among the made files (`plugins/crimson-desert/src/by_group.rs`): its packed files as copies, which are also what the
  game is given, the folders beside its plugin as copies too. Every other mod is as before.
- The review found seven more points, all repaired: links to the mod's own files that a script could have written into, a drive without hard links, a scene of another length, files Stroma
  changes for the game, the closest of several named folders, memory with large mods; and old DLLs cleared while a Steam library's drive is away. Tested by the suites; the run in the game
  below was before these and has to be repeated.
- TESTED in the running game (75 s, a test profile with Loading Screen Character Idle on): the mod found its folder and its 76 variants, put other scenes in up to 13 times, and
  what the game is given was the same each time; the mod's own files didn't change. Not seen: a loading scene on the screen, as no save was loaded.

## 2026-12-27, the audit (#77) is done

- **Found:** each version of Stroma left its DLLs in the user data's `VFS\` for good (134 folders, 71 MB on the development PC). Cleared at a start now (`folder_dll::clear_old`): this
  version's own and those a game's note names stay, and nothing goes while a library, a drive or a note can't be read. TESTED on the real setup
  too: 131 folders went, the three the games' notes name stayed.
- Looked at without a find: every command, setting, event, export and style is used; logs, updates, tools and the generated folders are kept within bounds.
- `ARCHITECTURE.md` still called the VFS and Nexus links planned, `VFS.md` the folder DLL 64-bit only: corrected.

## 2026-12-27, The Witcher crashed at every start

- Found while trying #106: `witcher.exe` crashed about 2 s after the start, with any mods or none, with or without the overlay. The one thing that mattered: a folder `System` in Game
  Output, which the first run's log makes. The game runs in its own `System`; its handle for that was Game Output's, and its own files weren't found by relative names.
- **Repaired in the shared lookup** (`vfs-hook`: `from_game`, `make`, `listing::on_disk`), with tests that failed before: the game's own files by relative name; an empty folder in Game Output
  that hid the game's; a folder without mods that listed only what the game had written there.
- **The review of it found seven more points, all repaired.** One was older: when Game Output couldn't be written, a game replacing one of its files reached the real file.
- NOT TESTED: a real folder that can't be read, handles closed by another way than usual, files opened by their number (repaired by reading the code).

## 2026-12-27, the review before 0.59.0

- `/code-review` of everything since 0.58.0: 17 findings, all right, all fixed. In the Crimson Desert plugin (none of it released before): one mod's unreadable table no
  longer stops the others' conflicts or changes; a change is made whole or not at all where half of one breaks the game (look files); byte changes go into a DLC's copy of a record
  only where it is the same up to them; a renamed record is found by either name; what isn't known is refused instead of left out; shops that mods add are numbered as the game's.
- **The PC restarted by itself (blue screen 0x0A) at 07:33** in a comparison spread over P-cores and E-cores. One source file came back empty and was put together again from the session's
  record. Heavy runs only on the E-cores.

## 2026-12-27, Crimson Desert compared with DMM 5.6.5 (#98, #50)

- Both programs made the same mods in a copy of the game of their own; every file and table was compared. DMM only watched from outside.
- **TESTED**, 102 mods alone, 6 lists of six to eight together and 9 more picked for being refused: what DMM makes, Stroma makes, byte for byte in the game's
  own part of the tables. Beside that, Stroma puts new items and drops in the DLC's tables too. 159 mods before and after: none lost anything.
  In the tables made for four of the lists and for Stormsteel Crystal, the game's own readers read all but the 26 records they can't read in the untouched game either.
- Built from it: byte changes for the tables' older layout (`tables/older.rs`), XML fields by path (`partial.rs`), buffs (`buffs.rs`), decoded conditions and item
  uses (`forms.rs`), conditions by number, renaming, shops in the game's order, texts by path, many field names.
- **Differs on purpose:** a shop row's save number stays unique (DMM can give one twice); XML `[n]` goes by the element's own number, not its place.
- **Known limit:** conditions the game itself no longer has are refused by name (13 shop rows of one mod, the dye colors of two, 27 of Useful Loot's 273 drops); DMM carries its own list.
- **This PC:** the maker (safe code, the same number of threads each time) crashed in 20 of 24 runs spread over several P-cores, in none of 28 on the E-cores
  and none of 12 on one P-core, and once gave a wrong table without a word. Compare only results made on the E-cores.
- Not tried: these mods in the running game.

## 2026-12-27, adult content

- Nexus's API returns adult pages to anyone and leaves the filtering to the app. The account's own setting (behind their age check) decides now; no switch in
  Stroma. Nexus Mods tab, Choose Nexus Page and Collections; installed mods always show. Not known, or no one signed in: hidden.
- **TESTED** live with the real account's answer, and with "hidden" and "blurred" put in its place: Crimson Desert 252 of 2,693 mods, Cyberpunk's collections.
- One rule for pictures (`src/lib/adult.ts`): the Downloads view, a mod's page and window, the install dialog and a collection opened by its link follow the
  account too (found by the review before 0.59.0). A collection opened by its link still shows, without its picture. TESTED live on test data with the setting shown, hidden and blurred (Downloads and the page beside it); the install dialog and a collection's page by unit test and types only.

## 2026-12-27, the status bar's colour (#104)

- The hue the hero picture has most of, at one lightness, dark text; a grey picture gives its faint cast, or what glows in it. Without a game, without artwork,
  while a game runs and in high contrast: as before.
- **TESTED** live on test data with the artwork of Crimson Desert, Cyberpunk 2077, The Witcher and Skyrim; Home and back; the switch in the bar's menu.

## 2026-12-27, the backup import (#77)

- An import whose folder DLL couldn't go in only logged it: `import_backup` answers with the reason now, the notification says it and tries again through
  `set_mods_outside`. A failure after the copy no longer looks like a failed import, and closing Stroma waits for that part.
- **Found on the way:** Import Backup... from the palette right after a start had an empty list of libraries (read only once Storage or a game was opened).
- **TESTED** live on test data: a clean import (DLL, note and index in place), a foreign file in the DLL's place (reported, left alone), Try Again with it there
  and gone. **Not tried:** Windows' own file picker (answered by the test), a game that isn't installed.

## 2026-12-27, #106

- `folder_dll::start_exe` asks `steam_options::Steam::overlay_on`: the game's own setting, else the one for all games, on when Steam's file can't tell.
  Off: neither the overlay's DLL nor `SteamOverlayGameId` goes to the game. On: as before (Cyberpunk with ReShade needs it first).
- The setting is in a second `apps` block at the top of `localconfig.vdf`, not in the one with the Launch Options.
- **TESTED:** unit test, and a copy of a real file (right for four games). **Not tried:** a real game, started from Stroma with the overlay off; whether the
  game's own `steam_api` brings the overlay all the same.

## 2026-12-27, #81

- **Decided by the user:** every game's mods once a day while Stroma is open and no game runs, one notification for what is new. And from them:
  mods with an update first in the Downloads view.
- **Found on the way, there since 12-12:** the core sent an update's file as `file_id`, the interface reads `fileId`. No file was marked as the update, and Auto Update
  did one a mod and run. Fixed in `nexus/files.rs`; the other types of that form are right.
- **TESTED** live on test data against Nexus: the first check 20 s after the start, the notification and its button, what is kept, a second start that says nothing,
  the list by name and by date. **Unit tests only:** waiting for a game to end, several games in one notification. **Not tried:** a real game, a whole day.

## 2026-12-27, the review before 0.58.0

- `/code-review` of what is unreleased: 10 findings, all real, all fixed. Mods Outside Stroma: a game can't be moved or removed during the switch, a mod
  list that can't be read refuses it, closing Stroma waits for it, Cancel counts while a launch waits for it, and what is put back after a run is what the
  user wants by then. Crimson Desert's tables: a whole record is checked against each record it is made from, a search for one that fits can be
  cancelled, conditions inside lists, and two spellings of one place count as one in Conflicts.
- **TESTED** live on test data: an unreadable list, Cancel while waiting, closing during the switch, and the tests of #83 again. 159 real Crimson
  Desert mod files make exactly the same as before. **Not tried:** moving or removing a game during the switch, a real game, importing a backup.

## 2026-12-26, #35

- VS Code measured live in the sandbox first; the numbers and what differs are in `docs/VSCODE-PARITY.md`.
- **TESTED** live on test data: every category by click, Up / Down and Enter, following the scrolling, a search with counts and a click in it, nothing
  found, Escape, the sash and its double-click, a narrow window, all four themes, the ux-pass checker.
- **Not tried:** with a screen reader.

## 2026-12-26, #98

- **How the names were found:** by what mods copy from the game's own records, compared byte by byte. Examples: Useful Loot's 5,756 chances are each
  exactly 0.3, 0.4 or 0.5 of the game's two fields; Pack Leader's 20 raw item uses are the game's but for the drop's key; Collector's Second
  Chance's conditions have the codes and places the game's own of the same words have. A drop of another kind is only written in the form of one of that kind.
- **A record given whole** must say every field, or it is refused: nothing of the record it was made from stays in it.
- **TESTED:** 159 real mod files, before and after: 83 make more now, none less. Every record of the tables ten of them make reads in the
  game's own reader, but for 11 conditions which the untouched game's table has too.
- **Not tried:** in the running game.
- **Still refused, and why:** Useful Loot's 40 drops name conditions by numbers the game no longer has. Collector's Second Chance's store items name
  one by its number where the game now has it written out. Boss Gems (`buff_data_list`), Ring of Wonders (`base`), Stormsteel Crystal (`skill`'s
  `buff_level_list`, on which all its items depend) and Assassin Katana 1.0 use names or forms not known yet.
- **Time:** Useful Loot takes about 17 s when the mods are made (4 s before, when none of its 12,818 changes to characters were): each changed record is
  read again. Only when mods change, with progress.
- Long runs of the maker crash at random on this PC (0xC0000005, 0xC0000374, 0xC0000409), the version before as well; the same run passes when
  repeated, and the plugin has no `unsafe` code.

## 2026-12-26, #83

- **Cause, CODE-INSPECTED:** the folder DLL went in first, and the mods were made ready after it in the background. While the switch is off nothing
  keeps the index up to date, so a start in between read the list of an earlier time, or refused it after a game update. That this is what was seen
  then can't be proven: that run's log is gone.
- **TESTED** on test data with a stand-in for the game and Steam: the DLL comes after the index; a start the moment it is there has all 6000 files; Play
  Vanilla and a launch begun meanwhile wait, and the default profile is back after them.
- **Not tried:** a real game; the same order when a backup is imported (it uses the same function).

## 2026-12-26, #99

- **TESTED** with real old files of TrueHUD, powerofthree's Tweaks and SSE Display Tweaks in the running Skyrim 1.7.104: SKSE's own log leaves out
  exactly the seven plugins Stroma names, and loads the one it doesn't. In Stroma: the card, a click and the keyboard on a mod in it, the update's question with
  them, a wrong SKSE, Address Library missing, the flag in the list.
- **CODE-INSPECTED only:** the rules for 1.5.97 (from SKSE 2.0.20's source; no such game here). Not judged: a plugin that wants a newer SKSE, or
  refuses by itself when it is loaded.
- **Not tried:** a second launch after Play Anyway in the running program (a test covers it), the folder's question and this one in one launch, light and high contrast.

## 2026-12-26, #103

- **TESTED** live on test data: the view, the tab, the menus (Move Below, Compare and Always Win Over... only where they do something), folding by click
  and keys, search, a file that can't be read with Try Again, one mod file that changes two tables. On real mods (read only, 41 of them): six
  true conflicts between two Visible Sheathed Gears mods, no false ones seen; 0.8 s in a debug build.
- `/code-review`: 18 findings, all fixed, with tests.
- Found on the way and fixed: of two mods that add the same XML element, the upper one won.
- **Not tried:** the running game with such mods; ignoring a merged conflict, style sheets' and byte patches' rows, and the new note in
  the rule window in the running program (tests only); light and high contrast.

## Released before, and what wasn't tried of it

- **#100**, TESTED live with 29,470 mods: buttons, numbers, Go to Page, Page Up and Down, search, sizes, sources, order, another tab and back, a
  restart, during a scan, 242 px narrow, light and high contrast. `/code-review`: 6 findings, all fixed and tried.
- **0.55.0** (tag v0.55.0). In it, down to 0.54.0 below:
- **#101 and #85**, the user agreed to the plan. A mod shows in the Mod view on the right and the open tab stays
  (`workbench/modcard.svelte.ts`, `ModPlace.svelte`, `CardConflicts.svelte`; how it behaves: `VSCODE-PARITY.md`, "The Mod view").
- **TESTED** in the running program on test data: from the mod list, Conflicts (view and tab), Explorer, Plugins, Downloads and the Nexus Mods tab; notes cut short
  by a click, Alt+Left or another tab; rename, moving and undo, separators, a mod that is off, other games, Home; small windows, all four
  kinds of colours but Light High Contrast. Alt+Left after Go to Mod List comes back to the same row and scroll place.
- **Not tried of it:** Show Mod from Tools, a collection and a notification (the same code, unit tests only); the view
  moved to the side bar or the panel; while a game runs; deleting for real from it.
- **Left out of it:** dragging rows in its short piece of the list; the view isn't open again after a restart.
- **Also:** Collapse All turns into Expand All in the Conflicts, Saves & Settings and Explorer views too
  (`FoldButton.svelte`; the Explorer's reads every folder at once, `game_folders`). TESTED with 6,800 rows. In no list without the button before.
- **#102**, the open tab decides what the window shows (the user: both ways, hidden and with a message). `here` in
  `Workbench.svelte` is the open tab's game, `current` the last one (engine, running work). On Home and the like the side bars close, kept apart
  from game tabs (`without-game` in `State.toml`); opened there they say to open a game, with a button to it.
  TESTED live: every view, keyboard and focus, Alt+Left, Ctrl+P, menus, maximized card, restart on Home, light and high contrast.
  **Not tried of it:** Stroma without any game; dropping an archive on Home; a message's button from Home while a mod installs.
- `/code-review` over all since 0.54.0: 10 findings, all fixed. TESTED live but for three: Don't Save for notes that couldn't be saved, a mod's name
  clicked in a notification on Home, and Expand Folders during a refresh (that one by a unit test that fails on the old code).
- **Before publishing, TESTED** on test data: the genuine 0.54.0 updated to the real release file. No file lost or changed.
- **0.54.0 is released** (`main`, tag v0.54.0), released complete. In it: The Witcher starts with a mod that brings its own `witcher.exe`; Cyberpunk's REDmods are deployed
  and loaded (#95, `plugins/cyberpunk2077/src/redmod.rs`); **Set Up in Steam** (`steam_options.rs`) for Skyrim's line and Cyberpunk's
  `-modded`. The user agreed to build all of it on `main`.
- **TESTED on the real Steam** (12-26): Stroma's option stays in with Steam signed in for 40 s, comes out again, and all other options stay as
  they were. The user: Steam may be restarted for tests as often as needed.
- `/code-review` over all since 0.53.0: 13 findings, all fixed.
- Every question about Launch Options shows them as they are now and after (`steam_options::preview`, the code that makes the change).
  Tried with a stand-in Steam: set up, take out, cancel, Steam putting its own back, removing the game with a cancel at each question.
  The uninstaller's question is the same one, not run.
- **Before publishing, TESTED** on test data: the genuine 0.53.0 updated to the real release file. No file lost or changed.
- **TESTED in the running game** (a linked copy, 2.51): the first REDmod in the tool's list wins, so Stroma gives it the mod list from the
  bottom up. The game doesn't start redscript's compiler when `r6\cache\modded\final.redscripts` is there: it is only put there when a REDmod
  has scripts. With RED4ext both work either way. The real tool on real mods: 24 s, the second time 0.2 s.
- **Not tried of it:** a REDmod's effect while playing; Steam's own start with `-modded` through REDlauncher; Steam's cloud putting old Launch
  Options back; two Steam accounts.
- **0.53.0 is released** (`main`, tag v0.53.0), nothing unpushed. In it: #91, a downloaded save goes into a profile's own saves; #89, conflict
  rules; #96, alternatives in loose `.json` files; #94, the new update swap; and the small faults the live tests had left open. Its
  branches (`next/small-and-issues` and the five in it) are in `main`.
- **Before publishing, TESTED** on test data with the real release file: the update from the genuine 0.52.0, and one from a build that has
  the new swap. No file lost or changed.
- **Not tried of it:** anything in the real running games (a downloaded save, a conflict rule, the item mods); the uninstaller's two new
  lines and a real power cut; Resume of a download with a real account; a real LOOT run with Stroma closed in between.
- **#98:** field names only DMM knows keep
  about a dozen item mods from adding their items.
- **0.52.0 is released** (`main`, tag v0.52.0): #50, prebuilt packs and the table changes real mods use; #92, several archives in one. Not
  tried of it: prebuilt packs in the running game.
- **0.51.1 is released** (`main`, tag v0.51.1): "Do not ask me again" on the question before a permanent delete; mods an earlier version
  misplaced are put in place (`library/put_right.rs`); the mod list decides The Witcher's files of one name (#97). The branches
  `feat/confirm-permanent-delete` and `feat/witcher-names` are in `main`.
- **#79** has a plan in the issue; its test needs the real game on the screen.
- **Nexus page:** the new text and pictures are on it; the page itself is still an unpublished draft, which is the user's to publish.
- **Waits for the user:** a GitBook space on `main` for the guide; five pictures that need the real screen (`docs/GUIDE-MEDIA.md`).
- **Released without a test:** Skyrim from Steam. Asked for on 12-26, the user said no for now; nothing in Steam was changed.
- **Not tried for Skyrim:** a real free Nexus account; whole runs of DynDOLOD, Pandora and BodySlide; Nemesis, Synthesis, Wrye Bash, xLODGen,
  ESLifier; LOOT from its own installer; the game's own Creations menu; ENB; long play.
- **Known of the plugin list:** Creations got in the game later than `Skyrim.ccc` lists them would count as foreign files.
- **Read back:** the audit, its handover and the full test report were `HANDOFF.md` and `LIVE-TESTS.md`, taken out before the merge;
  `git show e2f425b:LIVE-TESTS.md` (or `:HANDOFF.md`) shows them.
- **Known and left so:** contrast and a close button inside a tab are as VS Code has them (`docs/VSCODE-PARITY.md`); a mod restored from
  the Recycle Bin comes back at the bottom of the list and off (in the guide: remembering every profile's place of a deleted mod is more
  machinery than it is worth).
- **Left from the audit, not tested:** something larger than the Recycle Bin with the bin on; Narrator by ear; 150 % display scale; a drive pulled out; a start
  slower than ten seconds, a game with a launcher of its own, Own Settings' first start.
- **Left as it was found:** "Mods Outside Stroma" is on for The Witcher 1, Cyberpunk 2077 and Crimson Desert. No test copy is running.

## 2026-12-26

- **The review of the five branches together**, fixed: a renamed mod could leave a rule that made its profile's list unreadable; Mark as
  Tool threw away what an installer chose and what the tool had written; the rule window stopped at packed files without names; an item
  added in a second way counted as missing; two choices of one mod could share a name; an archive with a save and a mod gave only the
  save; an update that has variants for the first time didn't ask; own saves stayed on when adding a downloaded one failed; plugin list
  changes were forgotten before they were in the profile.
  **TESTED** in the window, all five branches in one build: conflict rules with a stand-in game (window, both menus, undo, what the game
  gets), downloaded saves, alternatives in `.json` files, Mark as Tool with changed files, a plugin list changed while Stroma was closed,
  a download cut off. 16 real item mods for Crimson Desert come out byte for byte as before the fixes. **By unit test only:** the renamed
  mod, packed files without names, saves that can't be added, a mod that adds its item in a second way.
- **#94, TESTED** with two builds of this branch signed with a test key, from a local server: Restart to Update, updating on quit, a
  leftover `Stroma.new.exe` cut short, a program that holds `Stroma.exe` (nothing changes, the update stays ready), and Stroma killed
  at ten moments around the swap: there is always a whole `Stroma.exe`. **Not tried:** the uninstaller's two new lines, a real power cut.
  Before its release: the update from the release before, as always, and one to it from a build with this swap.
- **#91, built** (`library/downloaded_saves.rs`): the game's file says what its saves look like (`save-files`, `save-folder`). A save goes only
  into the profile's own saves; a taken slot or name is never replaced, the next free one is used, so nothing has to be asked or backed up.
  TESTED in the window with a stand-in game: Cancel changes nothing; own saves turned on and only the downloaded one in; the notification
  and Show Saves; a second save of the same name gets "(2)"; the first one again is named as there already; the real saves are untouched.
- **#89, conflict rules, TESTED in the window** (hidden desktop, stand-in game): adding from both menus, for all files, a folder and a file;
  what changes shown first; changing, removing, Ctrl+Z; the game got the files the rules say, and the old ones after undoing. In the tab: rows,
  menus, Delete, Enter, search, Show, closing and opening it again. A file taken away outside Stroma and a mod moved against a rule are said.
- **How a rule counts** (`library/rules.rs`, `game-api/src/order.rs`): the winner comes right behind the mod it wins over, for those files
  only; the most exact rule counts; two that say the opposite, or go in a circle, don't. The old `wins-over` is read as such rules.
- **#96, TESTED** on copies of 141 real mods: the 22 whose loose `.json` files replace each other ask, no other does. How they are told
  apart is at the top of `alternatives.rs`. In the window: installing with the mouse and the keyboard, one of each set in the dialog and
  the mod list, undo, Cancel.
- **Found with it and fixed:** a file with both `patches` and `targets` only got its patches (5 of 214 mods). And changes that name a
  record the mod couldn't add were still made: shops, recipes and enemies with items that don't exist. Compared over the 26 real mods
  that add records: only such changes are gone, and two mods can add their items now. **Not tried:** any of it in the running game.
- **Left:** fields that only DMM has names for keep about a dozen item mods from adding their items (an issue lists them).
- **Small findings, TESTED in the window** on test data: the plugin list changed while Stroma was closed (`Launch Plugins given.toml` beside
  the list keeps what the run was given), a cut-off download back as paused with Resume and Cancel (`<name>.part.meta`), an archive whose
  notes name another game, Mark as Tool > Nowhere bringing back the archive's own folders, the roles (UX checker: gone).
  **By tests only:** readmes of one name, the stopped import's count. **Not tried:** Resume with a real account, a real LOOT run with Stroma
  closed in between, Narrator by ear, the four parity checks whose status bar selector changed.
- A tool still running when Stroma starts again: what it wrote so far is taken over then, the rest at the start after.
- **#50, TESTED** over 214 real mods against the build before: 212 the same, 2 make changes now that couldn't be made. The three with the
  most changes read back record by record as the game reads them, none fails; the tests with the installed game pass.
- **`Trust100`** (336 changes to all characters that match) took about 7 minutes a launch, 17 s now: names are compared without being
  rewritten, and simple changes are made and checked on the threads that read (`simply` in `tables/info.rs`), the rest as before.
- **An import** from another mod manager leaves archives side by side in a mod as they are: nobody could pick one there.
- **#97, decided by the user and built:** the mod lower in the list wins a name, whatever folder it is in (`by-name`, docs/VFS.md).
  Tested with a stand-in game that writes down what it reads: started from Stroma and from outside, it got only the lower mod's
  copy, and the other one's after Move Below. On a copy of a real setup no name is brought by two mods any more; a large pack at its
  bottom then beats about 20 single mods whole, so the changelog and guide say to put packs above them. Not tried in the real game.
- **The Witcher's mods, from the user's setup:** seven mods lay where the game doesn't look. Six were installed before 0.51.0 knew their
  places; the seventh (`Scripts` with `.luc` files) had no rule yet. All seven are put right on a copy of the library (files' names, not
  their contents), a second look finds none. What each of 46 archives comes to was read with `check.rs` `real_mods`. A mod whose readme
  says to unpack a save and replace a quest file in it can't be placed by Stroma: it goes into Override, where only a new game reads it.
- **Seen, not changed:** after Found Files deletes a day, one read of the deleted folder fails and is logged; the list is right after it.
- **Updating from 0.50.0, passed:** a library made by the released 0.50.0 (three games, 21 mods, three profiles each, own saves) updated to
  a build of this branch. Cut and altered downloads are refused; ending Stroma while the update is ready, and at nine moments of
  the update, leaves a Stroma that starts and all data as it was. Going back to 0.50.0 on the same data works too. The update key was
  one made for the test, not the real one.
- **Pictures:** 17 taken with the release build and a throwaway library (GUIDE-MEDIA.md).
- **Fixed, found on the way:** undoing the move of mods that stood apart selected everything between them; a Nexus Mods file named
  "....zip" made a mod with ".zip" in its name.
- **Also fixed:** "Game version 2.51" in a file's name lost its number; the guide's search put "Skyrim's Tools" before "Tools".
- **Skyrim's name:** it was added as "TESV - Skyrim" (its exe's name); its definition names it now (`called`). A game folder already
  added keeps its name.
- **The import's offer when a game is added, passed:** a made-up Mod Organizer 2 instance was offered, and Import... opened with it. An
  instance without the game's path was missed because of that name; the fix is tested by the name only, not yet through the window.
- **Moving a plugin, release build:** the dot after about 0.1 s, the row after 0.2 s.
- **Collections, passed:** into a new profile (11 mods), 20 optional mods asked one by one, cancelled, continued, finished without the rest.
  Not tried: the website's button, a newer revision. To think about: 20 questions one after the other could be one list with ticks.
- **Read against the app:** all names in `setup/settings.md` are right. Corrected: "Duplicate Profile...", and that profiles can be seen side
  by side (there is one group of tabs); the live Nexus page says so too and changes with the release.
- **The Command Palette's order** is VS Code's (checked in its code): the ones used last first, the others by name.
- **A stand-in game, for what moves or deletes files:** a test-only build reads a made-up Steam folder and opens no `steam://` link (two lines, never
  committed); a tiny program plays The Witcher's exe. Passed with it: Clean Up (all three choices, Found Files, Put Back, Make a Mod), Play
  Anyway with another program's DLL in the way, the lock, Play Vanilla, tools, own saves, backup, removing a game and importing it again
  without a difference, a start outside Stroma with its notice.
- **Fixed, found with it:** a clean-up's and a backup's name had UTC's day; with the lock off, a start cancelled in Steam left the game as running
  until Stroma was closed (Stop Waiting is in the menus now); "default profile" where all else says main profile.
- **Fixed:** Add Game's question named the drive's `StromaLibrary` when another library was made its drive's default; the mods went into the default.
- **More with the stand-in game, passed:** the "Was Updated" card, a tool's file into its output mod, Get Started step by step from fresh data,
  unsaved changes (a start outside plays the saved list, Launch saves first), Show in Game Log, loose files into `Data\Override`.
- **On test copies, passed:** Own Settings, Copy Saves To, Let This Mod Win and back. A test covers two JSON mods changing the same text.
- **Release build of d34b567:** four games, seven views each, no script error.
- **Not a fault:** Escape in a right-click menu inside a window closes the window too, as VS Code's does.
- **Seen working:** the menus named in the guide's pages; a collection's files installed one by one (Install, Install This File, Replace); Show, Filter, Sort and Hide from Browser
  in the Nexus Mods tab have the guide's words.

## The user's decisions on the UX audit (2026-12-23), all built

- Deleting: to the Recycle Bin, the old one only after the new one is in place, a question only when something is really lost.
- Clean Up Unused Mods: a tick deletes. A new mod is on in the profile it was installed from, off in the others (a setting changes that).
- Order: dragging stays, several at once. Undo: the last 50 changes of a profile until Stroma closes; not in the Edit menu.
- Keys and names as VS Code's, one name for each action. While dragging: the line, rows don't move apart. A refused drop says why.
- The title bar's box: mods by default, `>` for commands. Explorer: one click previews, a double click keeps the tab.
- A mod's files: all that VS Code's Explorer has, a flag on a changed mod, a notice before an update goes over it.
- A drop at a place with a free account: remembered until the file comes, at most until Stroma closes. Updates never by themselves (#46).
- Decided without the user, to confirm: an ignored conflict (#84) is one file between two mods, per profile, none by default.
- Left out, to ask about first: undo of changes to a mod's files and in Fix Files; renaming, cut and paste in Fix Files; Ctrl+drag to copy;
  an `.exe` dropped on Tools; logs of mods and tools in Game Output.

## 2026-12-25

### The table changes real mods use (#50) and several archives in one (#92)

- **#50:** `add`, `list_extend`, `list_merge`, `new_record` with a template, and `match` with `$in`, `$nin`, `$gt`, `$contains`, `$ncontains` and
  `$and`: all that 214 real mods use. Changes to one record are made together, records are read on up to 4 threads.
- TESTED, 214 real mods with the build before and the first one with the new forms: no result differs but where a change is made now that
  wasn't before. 31,277 changes: 84 s before, 19 s after. The rework for `match` after it passes the tests of the plugin only.
- **#92:** each archive becomes a folder, the plugin finds variants or modules in them; a rar inside a zip fetches 7-Zip, as a rar does.
  TESTED through the window with five real ones: two of Crimson Desert, three of The Witcher.

### Release 0.51.0, tests in the real app

- **Saved mod lists, TESTED** (hidden desktop): the dot, Ctrl+S, Undo back to clean, Save, Don't Save and Cancel for a tab and for closing
  Stroma, Revert File, Save All; ended by force, the changes are back with the dot; a mod installed, renamed or deleted meanwhile stays so.
- **Plugins, TESTED:** a moved plugin gives the dot, Don't Save brings the order back; LOOT's 41 moves are taken over with the dot (saved at
  once without a tab), Undo works.
- **Import from Mod Organizer 2 2.5.2, TESTED** with a setup made for it: two profiles, a separator, the overwrite folder; the same order and
  the same ones on, of mods and plugins.
- **Import from Vortex 2.12.0, TESTED** with a setup made for it (6 mods, 3 profiles, a game folder of its own): the profile in use, one not in
  use, one never opened there (named as unsorted), and after Purge Mods, also with the game's own list emptied. All as in Vortex.
- **The import through the window, TESTED:** Choose Folder..., the copy's size, Cancel halfway, Import Again (only what was missing), a second import
  into a game that has mods (its profiles get names of their own), Open, Filter Mods. Repaired: importing again said "0 mods came into".
- **Not tested:** the user has no Skyrim setup in either manager, so no long-used one was imported. Order rules between Vortex's mods only
  have their unit tests.

### After the release issue: three faults found by the work on #50 and #92

- **Repaired:** an archive whose only top folder is the game's own (`character`, `ui`) lost that folder. TESTED over the file lists of 601
  Crimson Desert and 370 Witcher archives: two change (20454: none of 98 files was used before; 26689: one of 3 wasn't), both rightly.
- **Repaired (`91c5bcc`):** a mod's own copy of the game's pack list or packs no longer goes over the game's; a file Nexus lists with size 0
  downloads.
- The work on #50 and #92 itself is on `feat/more-mod-forms`, which holds this branch; it isn't part of the release.

### The real Skyrim with the 51-mod list (1.7.104, SKSE 2.3.1), and what it showed

- **OBSERVED:** main menu, a new game (Alternate Start's cell), a save, and out through the game's menu with exit code 0. The save lists the 45
  plugins of mods in the profile's order; saves and settings went into the profile, the user's own files are unchanged (compared).
- **OBSERVED, who wins inside a .bsa:** two test mods with the menu's logo in their archives, one of them another object: the plugin that
  loads later shows, both ways round, as Conflicts says.
- **Repaired, the file system's speed:** every lookup checked the whole index again (`Stored::new`). It is checked once now, as the DLL starts.
  Launch to the game's window: 13.8 s before, 3.9 s after (release builds, several runs each); a debug build over 3 minutes, now 10 s.
- **Repaired, a false "changed the plugin list":** Skyrim writes the plugins that are off at the top of its list at every start; that
  counted as moved, and they lost their place (`plugin_files.rs`, `changes`).
- **Repaired:** a free account's needed mod goes before the mod that needs it also when its profile isn't open. Tried in the window with a
  pretended free account, links from the site, another profile open. The menu says why a Load After isn't possible.
- SKSE itself says when the Address Library is too old for the game; Stroma doesn't yet.
- Closing the game's window while it still loads ends it with 0xc0000005, with the builds before and after this work alike.

### Updating from 0.50.0, tried in a test copy

- A library made by the official 0.50.0 (3 games, 18 mods, 3 profiles each), updated to the branch through Restart to Update, with test builds
  signed by a throwaway key and a local server: every file kept (one mod's `Mod.toml` got a new line), the same order, on and off, notes,
  own saves, tools, settings and shortcuts.
- Cut short: a download cut off or damaged leaves 0.50.0 usable; killed at nine moments around the restart, 0.51.0 starts and the data is
  whole; quitting with the update ready puts it in place; 0.50.0 still opens the data afterwards.
- Left as an issue: the moment in the swap in which no `Stroma.exe` is there (`update.rs`, `swap`).
- **For the next test with new user data:** a first start adds every `StromaLibrary` on the PC's drives, the real ones too. Write
  `last-version` into `State.toml` first.

### Skyrim, step by step

- **Asked for on 2026-12-25, right after the plugin list and before the archives:** install many different mods of each supported game
  (Skyrim, Cyberpunk 2077, Crimson Desert, The Witcher) from Nexus Mods in a test library, never the real one; compare where their files
  went with what their pages and requirements say. Also together: mods that clash (who wins, shown and in the game), mods that need
  another (missing, off, in the wrong order), compatibility patches (last, and with one of their mods missing; chosen in an installer),
  and a whole list with mods turned off, updated, removed and undone. Repair the general rule behind each failure, with a test; report per game what
  worked, what was repaired and what is open. Then steps 4 and 5, then a review of the branch. No merge or release without the user.
- **The mod round, so far:** the sample is chosen from Nexus's most endorsed mods and, for Skyrim, from large collections (real mod
  lists). Nexus tells what is in each archive without a download (`modFileContents`), so the rules are tried on the lists (test
  `real_mods` in `library/check.rs`), then on real downloads. One request at a time: two at once were refused (429).

  |                | Lists, without an installer: every file placed | Real archives installed through the window |
  | -------------- | ---------------------------------------------- | ------------------------------------------ |
  | Skyrim         | 967 of 1,003                                   | 145, with 138 installers: none failed      |
  | Cyberpunk 2077 | 898 of 937                                     | 41 of 41                                   |
  | Crimson Desert | 514 of 601 (503 before the last repair)        | 35 of 40 before it                         |
  | The Witcher    | 314 of 370                                     | 30 of 34                                   |

  What is left is nearly all tools, saves, prebuilt packs, pictures and several archives in one.

- **Repaired in the round:** archives that start in Data, files beside the exe, managers' leftovers; installers (mods they ask about, files
  without a destination name, bzip2/LZMA/PPMd archives, all choices empty); requirement notes (3,797 real ones read: patches and "one of
  these" aren't ticked); compiling a mod with 8,000 files (31 s, now 0.6 s in a debug build); ReShade presets by their content;
  Crimson Desert's bundles, DLC paths and plugins' own files.
- **Tried with a list of 51 Skyrim mods (125 plugins):** order, a missing master named, USSEP off marks 6 plugins, undo, update, delete.
- **The test program's rare access violations** (once 3 in 30 runs, for a while nearly every run): cause unknown. Under a debugger, safe code
  returned to an address that was never written, which looks like the PC rather than Stroma. One processor core was suspected, but with
  the core pinned, checked and read back the test ran through on it too. A list that ends early there has to be run again.
- **Step 4, conflicts inside Skyrim's archives:** done (`game-api/src/packed/bsa.rs`, `[packed]` without an `order`: by the plugins). Tried on
  the 51-mod list: 192 files in archives lose, read in 0.7 s; MCM Helper over SkyUI and loose files over USSEP as expected; turned
  round with Load A.esp After B.esp, undone with Ctrl+Z. Archives of the older
  version 104 are only compared as stored.
- **Clashes, off and undo** in the lists of Cyberpunk 2077, Crimson Desert and The Witcher: right. Left as issues: #91 (a save as a mod), #92
  (several archives in one).
- **Step 5, second half:** known tools set themselves up (`[[tool]]` in `plugins/skyrimse.toml`, `KnownTool`, `library/tools.rs`), and an
  archive with only a program is offered as a tool. Tried with the real archives of SSEEdit, DynDOLOD, BodySlide, SSE NIF Optimizer, LOOT
  and Pandora: all start from Stroma. DynDOLOD refuses a library inside the user's profile, as the test's is. Not tried: a whole run of
  DynDOLOD, Pandora or BodySlide; Nemesis, Synthesis, Wrye Bash, xLODGen, ESLifier; LOOT installed by its own installer.
- **The review of the whole branch** (2026-12-25): eleven faults, all real, all repaired with tests: two questions about needed mods
  at once, or another quick pick over one, left an install hanging; DMM's JSON patches named after a plugin went into bin64; Crimson
  Desert's `ui\*.html` counted as readmes; "the game will crash if you don't have this" read as optional; a plugin moved behind one that
  needs it; "Save as Tool" didn't stick on a tool kept in the game; a readme on two levels stopped a mod; tools an install brought were
  overwritten when another profile was open; an installer's files outside Data; a tool's installer choices dropped; a free
  account's needed mods came after the mod. The 2,911 file lists come out as before; of 3,797 requirement notes two read differently, both right.
  The questions were tried in the window. Only tested in code: the way of a free account, and the others above.
- **Decided:** what an install does about required mods that are missing (#90): asked once before the install, in one list, as built.
- **That question, checked after building (ux-pass):** one and three missing mods, one off, keyboard only, unticking, Escape, an
  installer in between, a download cut in the middle and Retry, the checker. Repaired: rows couldn't be ticked with the keyboard, Tab left
  the box, Enter in an installer changed a choice, a retried mod would come in after the one that needs it. Not tried: a free account.
- **The Plugins view, checked after building (ux-pass):** 304 plugins, keyboard only, Escape in a drag, menus on every kind of row, a
  damaged plugin, undo, the empty list, the checker: no fault of its own.

### The live tests and the merge

- The seven small faults repaired, at the user's word, with tests for five of them; the drag's words and the notification's line break were only
  tried in the running program.
- Live tests on the user's screen: archives and files dragged and pasted from Windows, Maximize with a real pointer. One small new fault (4).
- With the Recycle Bin on for a few minutes: deleting, restoring, something larger than it. One small new fault (7). The bin is off again.
- With the Nexus Mods account: updates, versions, pages, pause and resume, links from the website. Two small new faults (5, 6).
- On the invisible desktop: a game dragged onto another library, 2.1 GB copied into a mod, High Contrast, the parity checks again.

## 2026-12-24

- Live tests run again on the new builds, with programs that see the mods, and with The Witcher 1 started three times.
- Interface tests 327 of 327; core 362 passed, 12 ignored.
- The project's working rules went into `CLAUDE.md` (from the audit's handover).
