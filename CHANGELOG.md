# Changelog

All notable changes to Stroma are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Highlights

- **Two things side by side.** Drag a tab to the edge, and see two profiles, two games, or your mods and their conflicts at once
- **Your mods with their pictures:** as rows, with icons or as tiles, each group on a card of its own
- **The Witcher 2,** with its script mods merged, so that you can use several at once
- **ReShade, set up for you,** with the effects your presets need and a look of its own for every profile
- **A theme of your own.** Change a color, and the window shows it at once
- **Coming from Mod Organizer 2?** Move your mods over without needing room for them twice, or just try Stroma out with the ones you have there
- **A collection stays as its author made it.** Want to change it? Make a copy, and compare the two any time

### Added

- **A collection's mod list is locked** (#147), so it stays as its author made it. A new profile made for a collection gets the lock once all its mods are in. You can play and use its saves, settings and notes as before. If you try to change the list, Stroma asks what you want: **Edit This List** or **Make a Copy...**. New versions come with the collection's next revision, not mod by mod. Profiles you already have stay as they are. **Lock This List** in a profile's right-click menu locks any of them
- **Your other profiles leave a locked list alone** (#147). When you update a mod that it uses, the new version goes in beside the old one, and the locked list keeps the old one. Before you change or delete such a mod's files, Stroma asks and names the list
- **See two things side by side** (#165), as in VS Code: two profiles, a mod list and its conflicts, or two games. Drag a tab to an edge of the list, and it opens there beside it; a profile from the side bar or a file from the Explorer works the same way. Or press **Split Editor Right** at the right of the tabs, or `Ctrl+\`. A change in one list shows in the other at once. Drag the line between them, double-click it to make both the same size, and go from one to the other with `Ctrl+1` and `Ctrl+2`. A half closes with its last tab. **Editor Layout** in the **View** menu has more: below each other, three in a row, a grid
- **Compare two profiles of a game** (#166): right-click one and choose **Select for Compare**, then the other and **Compare with Selected**, or use **Compare Profiles...** in the command palette. You see both lists side by side: red is only on the left, green only on the right, blue has moved, with where from and where to. Two versions of one mod, chosen options, conflict rules and, for Skyrim, plugins are compared too. What is the same is folded. `Alt+F5` goes to the next change, and the buttons at the top right swap the sides or show both in one list. The arrow beside a difference, or `Space`, takes it over from the left list into the right one; select several to take them over together. `Ctrl+Z` undoes it
- **A copy of a collection's profile is your own** (#147): it says which collection it is based on, gets none of its updates, and starts with its own saves, with an offer to copy the current ones, and with its own copy of Game Output. **Compare with Original** in its menu shows what you have changed since
- **Own Game Output** for a profile (#147): mods' settings, caches and logs that are written while it plays stay with it, and the other profiles keep theirs. Right-click the profile to switch it on or off, as with **Own Saves**
- **A collection's update says first what it would undo** (#147) in a list you have edited: mods you turned off or took out, versions you chose yourself, and the order. You can update, or make a copy of the profile first
- **A new look for the mod list** (#157): each separator and its mods stand on a card. The new **View** button, at the right above the list, turns the cards off (**Groups on Cards**) and hides the titles over the columns (**Column Headers**); the version then stands behind the name. It has the columns and the sorting too, and **Reset View**. To have the list nearly as before, turn off **Groups on Cards**
- **Hide Mods That Are Off** (#167): a long list shows only the mods you use. It's in the **View** button's menu and in the find box's filters, and each profile remembers its own choice. Above the list you see how many are hidden, and a click shows them. Moving mods never changes the hidden ones' order, and searching for a hidden mod shows it
- **More for several mods at once** (#164): with several mods selected, the right-click menu can update, track and endorse them, open their pages, and turn **Auto Update** or **Ignore Updates** on. `Space` turns all of them on or off. **Reveal in File Explorer** shows all the selected files, in every list. Entries that work on one mod only, such as **Rename...**, no longer show for several
- **Three views for the mod list** (#157): beside the list as you know it there are **List with Icons**, with each mod's picture in front of its name, and **Grid**, with the pictures as tiles. Press **View** above the list to choose. Everything works the same in all of them, dragging into order too; in the grid all four arrow keys move. A mod without a picture of its own, as after an import, gets its Nexus Mods page's: Stroma loads it once, when the mod comes into sight, and keeps it. Adult mods' pictures show only if your Nexus Mods account shows them
- **The files of one Nexus Mods page show as a group in the mod list** (#146, #157) when they are next to each other: one row with the page's name, which folds, and the files under it by their own names. Turn off, move, update or delete them together, or drag one out. In the load order each file stays a mod of its own. Another file of a page you have goes below the others now, no longer to the end of the list. For files that lie apart there is **Bring Page's Files Together** in a mod's right-click menu, which says first which mods would win then
- **Make a theme of your own** (#141): **Theme Designer** in the gear's menu starts from one of Stroma's themes and changes the colors you want, while the window shows every change at once. Each part of the window has a few main colors, and the others follow them; **Advanced** has every single one. Point at a color and Stroma marks where it is used. It also tells you when text gets hard to read, and what would do. A theme is one small file, so you can pass it on
- **Move your mods over from Mod Organizer 2 instead of copying them** (#132): the import now asks **Copy** or **Move**. Moving needs no second set of your mods: no room at all on the same drive, else as much as the largest mod meanwhile. Each original is deleted only once its mod is in Stroma. You can pause it, it goes on after a restart or a power cut, and **Move Back...** in the import report takes the mods back to Mod Organizer 2, to their old places in its lists. Copy stays the default
- **Try Stroma out with the mods you have in Mod Organizer 2** (#132): the import's third choice, **Try Out**, takes almost no room, as both managers share the mods' files. It's meant for a while only: a program that changes a mod's file changes it in both. **Try Out** in the status bar shows it as long as it lasts, and ends it: keep the mods only in Stroma, keep them in both with files of their own, or stop and have them out of Stroma again. It needs Mod Organizer 2's mods and the game's Stroma library on the same drive
- **Take Vortex's Mods Out** (#149): after bringing your mods over from Vortex, Stroma can take them out of the game's folder itself, so the game doesn't get them twice. It's in the import report and in **Check Game Files**. It removes only what Vortex still has a copy of and brings the game's own files back. Anything else goes to **Found Files**. Before, you had to go back into Vortex and press **Purge Mods**. A mod whose files Vortex moved there instead of copying them is named in the report, and comes in with **Import Again...** after that. Before, it came in without its files
- Stroma tells you when it runs as administrator, as Windows then blocks files that you drag in from File Explorer without a word (#156)
- **The PC stays awake while Stroma works** (#154): downloads, installs, backups and moves no longer stop because the PC went to sleep by itself. The taskbar button shows how far they are
- **The Witcher 2 is supported** (#169), with its script mods merged. Most of them bring the game's whole `base_scripts.dzip`, so only one of them could be used at a time. Stroma works out what each one changed and gives the game one package with all of it, so you don't need a compilation or a merged version. Where two mods change the same line, the lower one in your list wins, and the **Conflicts** view shows it
- **The Witcher 2's mods for the documents folder** (#169) install like any other, adventures of their own too. Stroma shows them to the game where it looks for them, switches them on and merges their scripts with the other mods'. Nothing is put into your documents
- **The Witcher 2's packages follow your mod list** (#169). Where two mods have the same file inside their packages (`.dzip`), the lower one in the list wins, whatever the packages are called, and the **Conflicts** view shows the file
- **The Witcher 2 and 3: Stroma tells you that your script mods work together** (#169), the first time two of them change the same script: it combines them, so you don't need Script Merger or a merged version. **Show How It Works** explains it in three short steps, and so does **How Script Mods Work Together** in the Help menu
- **Report a Problem...** in the Help menu (#69) packs what a bug report needs into one file: Stroma's log, your setup, the mod list, the game's last run. You see each text before, and choose what goes in. Your Windows name and your folders are taken out. It opens GitHub's bug form with your version filled in, and you drag the file into it
- **ReShade for your games** (#80): **Install ReShade...** in the **Mods** menu gets it from reshade.me, checks it and adds it as a mod, with its usual effects and those your presets need. A new version is one click away. Its page lists the presets you have: double-click one to use it, or drop a preset's file there. Each profile has its own look, and what you change in the game stays in it. You can hide ReShade's banner at the game's start. Stroma warns you before the install when a game's anti-cheat may ban for it

### Changed

- **Play Without Mods looks at the game's folder first** (#175). If files that aren't from Steam are in it, or changed ones, Stroma shows them before the start, as an anti-cheat can take them for a cheat. You can clean up or play anyway, and it asks about each file only once. Before, the game started with them and nothing said so. Stroma's own file is now always taken out, also when another version of Stroma put it there
- **The note beside Stroma's DLL in a game's folder is named after it** (#142), such as `pdh.stroma-vfs.toml`, so you can see what it belongs to. It was `StromaVFS.toml` for every game; Stroma replaces that one by itself
- **Clean Up says what it means for the setup you have** (#161): that it may not work the same again once the game is updated, even with the files put back, and what happens to game files you edited yourself. The button takes two presses: the first one asks, such as **Move 12 Files?**, the second one does it. **Take Vortex's Mods Out** asks first as well
- **A game Stroma doesn't support yet keeps its folder as it is** (#161). Stroma says so when you add it, with how to ask for support, and no longer offers to clean it up
- **Move to Library...** to another drive checks every copied file before the old one is deleted (#132). If a crash or a power cut ends the move, Stroma finishes it or takes it back at its next start, and tells you which. Checking takes a while longer, most of all on a hard disk
- **Stroma offers to open Nexus Mods links** when it starts and another program has them, or none (#46), with **Use Stroma** and **Don't Show Again**. Before, it offered this only right after signing in. A program that was removed no longer counts as having them
- **A large mod list starts sooner** (#150): Stroma reads the mods once before the game starts, not twice. A Skyrim list with over a thousand mods got from Play to the game's start in about 2 seconds instead of 4, with its files already in memory
- **The Witcher 3: mods that aren't in a finished script merge count now.** Many mod lists bring the result of Script Merger. A mod with the same script that came to the list later had no effect, and nothing said so. Stroma now merges it into the finished scripts and tells you once. What the merge's author left out stays out
- **The Witcher 3: an outdated Script Merger result is found before the start** (#158). Once an updated mod adds a function by itself that the old result still has, the game stops with a script error. Stroma now names the script, the function and the mod, and says to switch the old result off
- **The Witcher 3: script merges are kept** until a script, the mods' order or the game changes. In a list of 121 mods Stroma's part of a start went from about 1.5 to 0.1 seconds once the merges were made, and the conflicts are there at once after a change to the list

### Fixed

- **A game that starts while a dialog is open locks the window over it** (#129). The dialog waits underneath as you left it, ticks included. Before, it stayed in front while the keys went to the lock behind it
- **No half set of mods where Windows or a security program blocks a part of Stroma** (#172). The game could run with some of the mods' files only, or write into its own files, while the log said that it had started with its mods. Now it runs without mods then, and Stroma says why
- **The label at the end of a selected row can be read in Light+** (#177), such as **recently used** in the command palette
- **The window comes back when what draws it crashes** (#156), for example with the graphics driver. Before, Stroma showed an error page or stayed gray and couldn't be closed. Now it loads the window again and tells you, or starts again if that doesn't help. Work that was running then, such as an import, is stopped as with Cancel, and downloads are paused, so nothing goes on unseen
- **A tool kept as a mod finds the game's own files better**: it gets the DLLs that lie in the game's folder, and tools that look for their files by their command line find them. Before, the Creation Kit installed as a mod didn't start, or couldn't find its settings
- A side bar or panel that you close by dragging opens at its earlier size again, not at its smallest
- **Bringing your mods over from another mod manager makes the profile you used there the main one** (#125), also when that setup has a profile named Default too. Before, a start from Steam could load the other profile's mods
- A game that is in two libraries, as after restoring a backup into another one, says on Home which library each is in
- **Check for Mod Updates** says so when a game has no mods it can check, where it said that every mod is up to date
- Adding a game no longer shows an error when Steam's list of the game's files is missing, as after its download cache was cleared (#125). Check Game Files and the first start still tell you
- After an import from Vortex, the message says it when Vortex's mods are still in the game's folder (#125). Before, only the report did
- **Shutting down Windows no longer loses a text you haven't saved** (#154). If a file you changed in Stroma isn't saved, Windows says so and lets you go back or shut down anyway
- With mods on, The Witcher 3 used old copies of two Windows DLLs (`Wldap32.dll`, `normaliz.dll`) that lie in its folder and that it doesn't use without mods. Such files of the game's own stay unused now
- **"DSOUND.dll didn't load" says why now** (#160). When the game's own folder has another version of a mod's DLL, the game uses that one, and Stroma says so, instead of calling the mod's broken. When Windows refuses a DLL, its reason is shown. A mod whose DLL can't be used for that reason has a warning in the mod list, and Stroma asks once before the game starts, with **Check Game Files** to take the other one out
- **Check for Mod Updates no longer calls mods up to date that it couldn't check** (#159). Stroma left out mods whose file on Nexus Mods it doesn't know, as many are that came from another mod manager. Now it goes by their version, and names those it still can't check
- **A new version that its author gave another name no longer ends up as a second mod beside the old one** (#159). When it comes from the same page and has mostly the same files, Stroma asks whether to replace the old version. The same file downloaded a second time asks too, and its button says **Reinstall**
- With the question about deleting for good turned off, the questions before a mod is replaced now say too that what the Recycle Bin doesn't take is deleted for good (#159)
- **Stroma no longer offers the wrong file as an update** (#145). Where Nexus Mods doesn't link two files, Stroma went by their names, so "Splash Screen 05" could be replaced by "Splash Screen 12", and an optional file by the main one. Now such a mod gets a **?** in the list: a click shows both files, and you say whether the newer one is an update. **Auto Update** and **Update All Mods...** leave it alone until then. Files that differ only by a number are taken for variants when there are three or more
- With several files of one page installed, each now gets its own update (#145); before, only one of them did. The button shows the date where the new file has the same version number, and a sign in the list says when a mod's page no longer offers its file
- **An update no longer replaces a mod that was merged in Mod Organizer 2 without asking** (#146). **Merge** there puts several files into one mod, and Stroma knew only the last one, so an optional file could take the whole mod's place. Now Stroma asks before anything replaces such a mod, and **Auto Update** leaves it alone. This goes for mods you import from now on
- **A drive that goes away during Move to Library...** (#132): the game stays whole where it was, but Stroma forgot the half copy on the other drive and refused every new try. Now it clears that copy away at the next start with the drive connected. An import whose drive goes away stops and says so
- Names and searches in Japanese, Chinese or Korean (#156): the Enter that confirms a word no longer saves the name or closes the box, and Escape and the arrow keys stay with the list of words
- A mod whose archive has the wrong ending installs (a RAR archive named `.zip`, for example). Stroma called it damaged; now it goes by what is in the file, as other mod managers do
- The Witcher 3: better script merges, found by comparing 1,384 pairs of mods with what Script Merger's KDiff3 makes of them. With large overhauls a merged function could run into the next one, or a script could come out twice, so the game wouldn't start. A line that one mod changes and another turns off is now shown as a conflict instead of being lost. Fewer functions are taken whole from one mod, so more changes of both are used
- **The Witcher 3: a mod's script from an older version of the game gets what the game has added since, also when no other mod changes that script** (#151). Before, Stroma did this only where it merged several mods, and one such mod could make the game switch off all merged scripts. Of 28 mods tried together, 26 play now instead of 19; Stroma names the other two before the start
- **Hogwarts Legacy: a profile's own saves and settings work again** (#114). The game now keeps them in `%LOCALAPPDATA%\Phoenix` on some PCs, where Stroma only knew `Hogwarts Legacy`, so such a profile played the shared ones. Stroma knows both now
- Crimson Desert: when two mods add entries to the same list, both stay in more kinds of lists: where weapons and tools hang on a character, sockets, bones, shapes and some settings. Before, such a list was the lower mod's alone, so a sheath mod could lose its pike to another one. **Conflicts** names the single entries there too
- Crimson Desert: where Stroma puts several mods' copies of one of the game's XML files together, a mod made before a game update no longer takes out what that update added. An entry goes only if the mod still has it as a comment, as most authors leave it. Characters' looks and what models are covered with are as before: what a mod leaves out there is gone
- Crimson Desert: the same goes for an XML file that only one mod brings (#153). A key bindings file from before a game update took away the keys for what the game got since; now the game keeps them, and Stroma tells you once which entries it kept
- Crimson Desert: a list that a mod brings with a wrong count of its entries gets the right one, also when the whole list is the mod's
- A game that Steam moved to another drive counts where Steam has it now, also when its old folder stayed behind with some files (#152). Before, Stroma showed the old folder while the game started from the new one, and a start from Steam could come without mods until the next Play. Stroma's own files leave the old folder too
- A mod whose folder is gone, because it was deleted in Windows' Explorer for example, can be deleted from the mod list. Before, Stroma only said that the mod doesn't exist
- With the drive full (#126), the mod list still opens when a mod's folder was added, a new mod that couldn't be put into the list leaves no empty folder behind, installing says that there is not enough space instead of calling the archive unreadable, and deleting a mod asks whether to delete it for good, as the Recycle Bin has no room either

## [0.66.0] - 2026-12-29

### Added

- **Find the Faulty Mod...** in the Run menu and a game's right-click menu (#116): Stroma starts the game without your mods, then with some of them left out, and asks each time whether the problem was there, until it can name the mod. 100 mods take about 8 starts. Your list stays as it is, and the game plays copies of your saves and settings meanwhile
- Skyrim: Stroma marks what BodySlide, Nemesis, Pandora, TexGen or DynDOLOD made once the mods it was made with are others (#116). The mark names them, and the mod's right-click menu runs the tool again. It counts from the tool's next run on, for what it writes into a mod
- **Download History** in the Nexus Mods tab is kept by Stroma now (#108). Every mod you download with it goes in at once. For what you downloaded before, press **Get My Download History**: Stroma goes through the game's mods on Nexus Mods once, you can stop and go on later, and it never does that again by itself. What was already read is taken over. If you also download on the website, **Read Again** is in the **...** menu
- The Witcher 3: when two mods newly change the same lines of a script, one message at the start says which mods, in how many places and who wins, with **Show Conflicts** (#123). Each is told once. **Conflicts** also says how many other changes of the losing mod are used

- The Witcher 3: the game's settings and menus that lie loose in `bin\config` (`visuals.ini`, `rendering.ini`, `graphics.xml`) are put together from all mods that change them (#124); before, one mod's file counted whole. A mod's file for an earlier version takes nothing out any more. Where two mods give one setting different values, the lower mod's counts, and **Conflicts** names the setting with both values
- When a mod wants another value for a menu setting than the one you have, Stroma says so once (#124). Yours stays
- Each save remembers which mods it was made with, in every game (#128). When some of them are off, gone or another version now, **Saves & Settings** says so beside the save, and its right-click menu turns on those that are off. Stroma knows it for saves made from now on; in The Witcher 3 also for older ones, as the game notes the mods itself
- Stroma copies your newest saves before a start when mods they were made with are off, gone or another version now (#128). What a mod adds to a save is lost once the game saves without it, and turning the mod on again doesn't bring it back. The copies are in **Saves & Settings** under **Copies**, with **Copy To** to play one again; about 20 are kept
- **A color of its own for each game** (#131): choose it with **Choose Game's Color...** in the right-click menu of the status bar or of the game on Home. The bar shows it while a tab of that game is open, with text that stays readable. **Use the Artwork's Color** goes back
- The settings have a tab for the open game (#131): its color, **Load Mods When Started Outside Stroma**, its downloads folder, and what is the open profile's own. Until now these were only in menus
- Crimson Desert: after a game update, the warning flag in the mod list also names mods that replace a file inside the game's packs, such as a texture or a screen, when the update changed that file (#139). It counts for mods you played with before the update
- The first time two of your mods change the same file, one line under the list says that the lower one wins, with **Show Conflicts** (#125). It comes once and never again. Resting on the **Priority** heading says it too
- **A download or an install that fails keeps a row in the mod list** (#125), where the mod would be: with why, **Retry** and **Remove**. Before, only its notification said so
- **Mods you bring over keep your edits** (#121): after an import, Stroma compares the mods with the archives they came from, in the background. The import report names the files that differ, and **Keep as My Edits** has updates ask before they replace them. What you chose in a mod's installer is found from its files where only one answer fits, or read from Vortex; for the others there is **Choose Again...**
- Mods from Vortex know the archive they came from (#121), so they can be installed again from it
- **Lite backups** (#133): untick **Mods You Can Download Again** in **Back Up...**, and the backup leaves out what Nexus Mods still offers. 767 MB of Cyberpunk 2077 mods became 3 MB. Stroma tells you both sizes first, and your own mods and changed files always go in. Restoring takes the files from your PC or downloads them, and puts every mod together as it was. If a file is nowhere to be found, Stroma stops before it changes anything and names the mod: give it the file, or restore anyway without it
- **Uninstalling keeps your saves playable** (#127): when a profile has saves of its own, the uninstaller names them and offers to copy them to the game, where nothing is replaced. It also says how many were made with mods, as those may not work without them. **Remove Game from Stroma...** offers the same. Before, you had to cancel and move them yourself

### Changed

- **One page and one row for each mod** (#144). A mod's page looks the same before and after you install it: its description, changelog and downloads, and once it is installed its files, conflicts and notes join them while you read on. Each file is listed once, with whether it is installed, downloaded or on Nexus Mods; older downloads are folded at the end
- **Install... asks which files you want** when a mod has several (#144), with the main one ticked. The row says how many there are and how many of them are installed. Before, Install took the newest download, even if that was an extra
- **A new first start** (#125): Stroma begins with what you have, the mods of Mod Organizer 2 or Vortex to bring over, or your games to pick from. No sign-in and no theme to choose first, and the Get Started page is gone: its steps stand in your mod list. **Get Started** in the Help menu opens the card again. The profile you used in the other manager becomes the main one if the game had no mods in Stroma, so it also plays from Steam
- **Fewer questions when you add a game** (#125): Stroma no longer asks where its mods should live (the empty list shows it, with **Change...**), and its folder check only speaks up when it finds something. Its mods now also load when you start it from Steam or a shortcut, without Stroma asking first. A game whose anti-cheat may ban for mods stays off, and Stroma says so. What you turned off stays off, and the plug on the game's picture still changes it
- **Stroma asks you to sign in when you first download something** (#125), and says which mod it is for. After signing in, the download goes on by itself. Before, a download without an account only opened the mod's page, or failed
- **Set Up in Steam...** is offered once for a game that needs it, after you played it from Stroma (#125): Skyrim, and Cyberpunk 2077 with REDmods. Before, a message came at every start of Stroma for REDmods, and none for Skyrim
- Before a collection is installed, Stroma says how many files a free Nexus Mods account downloads by hand (#125)
- **An empty mod list says what to do** (#125): **Browse Nexus Mods**, a file you have, a collection, or the mods another manager has for this game. Until you played with mods for the first time, the three steps to get there stand above it. It also shows where your mods live, with **Change...**. Once your first mods are on, **Ready to play** stands under them, with the button that starts the game
- **Several downloads share one notification** (#143) instead of filling the corner: how far all of them are, with **Pause All** and **Cancel All**. It opens to a row for each mod, from its download until it is installed. At the end one message says what came in, and if something failed, which, why and with **Retry**. Downloads that wait for **Install** share one too, with **Install All**. When many other notifications come at once, three show and the rest are behind the bell
- **The settings are easier to find** (#131): plain names in six groups, and a search that knows everyday words such as "dark mode", "popup" or "vanilla". It also finds what is set elsewhere in Stroma, such as the columns of the mod list, with a button that takes you there. Your settings stay as they are
- **What you download from Stroma installs by itself** (#125), with a free account too: Stroma opens the mod's page, you press **Mod Manager Download**, and the mod goes into the profile you asked for it in. Until then your list has a row for it. An update takes the old version's place. What you start on the website still asks with **Install**
- The account menu shows what needs you first, then your name, your Nexus Mods profile and your tracked mods, without a submenu (#131). The gear menu has the guide and the release notes, and **Settings** near the top
- In the settings, a box can be ticked with the keyboard (#131): `Space` or `Enter` on its row. Before, only the mouse could
- **A mod opens beside the list** (#130): a double-click or Enter shows its page on the right, and the list stays in view, where it was. The arrow keys go on through the list and the page follows. `Ctrl+Enter` or the button at its top opens it large, `Escape` goes back. Its text files open in a tab from **Files**
- **A conflict shows its two mods in the list** (#130): click a file in **Conflicts** and the mod that wins is green, the one that loses red. Your list stays where it is unless neither is in sight. The mod's page says who wins and why, with **Let the Other Win** and **Always Win Over...**
- A double-click or Enter on a mod opens its page from everywhere (#130), also while your mod list is open; before, it was only selected there. **Show in Mod List** in the right-click menu still does that
- **One page for a mod, downloaded or installed** (#130): the views Download and Mod are one. An installed download opens its mod's page, at **Nexus Mods** with the description, changelog and files
- Clicking a download or a collection only selects it (#130). A double-click or Enter opens it, and nothing moves before that. While a page is open beside the list, one click is enough and the page follows. Collections stay open in their tab
- A click on a text file in the **Explorer** only selects it (#130), so your mod list stays. A double-click or Enter opens it, and while one is open the next click shows the next
- Settings files in **Saves & Settings** and text files in **Found Files** open in Stroma with a double-click (#130), and no longer in File Explorer. Settings can be changed there while the game is closed
- **Game Output** opens beside the list like a mod, no longer in a window (#130), and its text files open in tabs. A file you have open there stays open when it goes into a mod
- In a narrow list the names keep their room (#130): Notes gives way first, then Priority. They come back with the room
- Games and tools that look through all their folders at the start do it faster with mods from Stroma (#137): folders to which a mod adds many files are listed about 7 times as fast as before
- Skyrim's main menu comes sooner when your library is on a hard disk (#137): the list of plugins Stroma makes for a start is no longer forced onto the disk each time the game writes it
- A save and the files that belong to it (its picture, the script extender's file) are one row in **Saves & Settings** (#128): **Delete** and **Copy To** take them together. Before, one could be left behind
- A mod's right-click menu is 16 entries instead of 24, in clear groups (#129). What you do with its files is in **Files**, what is about its page in **Nexus Mods**; what a mod needs right now stays in front. The Mod view, a mod's window and the downloads have the same submenus. **Filter Mods...** is in the list's own menu and the Edit menu
- One name for one thing (#129): mods are **turned on** and **off** everywhere. **Fix Files...** and **Choose Files...** are **Choose Where Its Files Go...**, **Mark as Tool...** is **Use as a Tool**, **Choose Nexus Page...** is **Choose Its Page...**, **Open to the Side** is **Open Beside the List**, **Play Vanilla** is **Play Without Mods**, **Mods Outside Stroma** is **Load Mods When Started Outside Stroma**, **Forget Library...** is **Remove Library from List...**. The Command Palette still finds them by the old names
- Stroma's questions are cards in its own window now, in the look of its sign-in, and no longer Windows' dialogs (#109). The install dialog and the others look the same. The keys are as before: Enter, Escape, Tab, and **Alt** with a button's letter
- Lists to tick or choose from are cards too, no longer in the box at the top (#129): the mods to update, to clean up or to rename, what a mod needs, a collection's optional mods, which file of a page, what goes into a backup, and a few more. The button says what it does and to how many, like **Delete 3 Mods**. **Clean Up Unused Mods...** therefore doesn't ask a second time
- **New Mod...** makes a new row in the list, and you type the name there (#129). **Rename...** in the Mod view is typed in its title, also with **F2**
- **Update All...** shows each mod's picture and both versions, and **What's New** opens what its author wrote about the new one (#129)
- Where a yes can't be taken back, Enter picks **Cancel** (#109): deleting something for good, overwriting a file that changed meanwhile, and the warning that mods may get an account banned
- The Nexus Mods tab doesn't read a game's whole mod list every day any more (#108). It asks Nexus Mods for the page you look at, so new mods show at once, and opening the tab for a game as large as Skyrim takes a second instead of minutes
- With that, a few things in the tab are different: a search looks at a mod's name and author, not its description. **Last Downloaded** is an order of the Download History only. Adult mods that your account hides aren't counted any more
- Where Stroma asks for your Personal API Key it says that the key is only for the test versions, and where it is kept (#134). Once Nexus Mods has registered Stroma, you sign in on their site instead
- A release has one program to download, **StromaSetup.exe** (#119). GitHub builds it from the public code, and anybody can check that (#27): `gh attestation verify StromaSetup.exe --repo Yorivel/stroma`
- **Back Up...** reads a finished backup again before it says it is done (#133), so a file that was written badly is told at once and not when you need it. It takes longer for that

### Fixed

- Skyrim: SSE Engine Fixes and other mods with a preloader (`d3dx9_42.dll`) work without copying it into the game's folder (#63). Before, Engine Fixes ended the game with "did not pre-load"
- Skyrim: mods brought over from Mod Organizer 2 come in with all their files where the game looks for them (#63). Before, a folder Stroma didn't know, such as a mod's own pictures or a tool, could land beside `Data` instead of in it. Mods you brought over before keep their places: **Choose Where Its Files Go...** in a mod's right-click menu changes them
- **Mod Manager Download** for a game you haven't added yet no longer comes to nothing (#125): Stroma opens, offers to add the game, and downloads the file once it is there. Another mod manager that had the links before Stroma still gets those
- Stroma's log no longer holds the key in a download link
- In the lists with pictures (Downloads and others), the author under the selected mod could hardly be read on the blue (#144)
- Skyrim: no terminal window flashes up any more when the game starts with SKSE (#126)
- Deleting several saves while Windows' Recycle Bin is off (or doesn't take them) asks once and deletes them all (#128). Before, it stopped after the first
- Skyrim: Stroma no longer says that the game crashed when that happened while it was closing, as it does at every end with some versions of RaceMenu (#126). Nothing is lost by it
- When another copy of Stroma on the PC has its DLL in a game's folder, turning on the game's mods outside Stroma says so, and what to do (#126). Before, it called the DLL a file that isn't Stroma's
- When a virus scanner or another program holds one of Stroma's own files for a moment, such as a profile or the settings, Stroma waits up to two seconds for it (#126). Before, the change was refused with "Access is denied"
- A game or tool that opens one file several times, or writes it from several threads or programs at once, keeps all its changes (#136). Before, the second one to write could put the old file back over them. And when a program crashes while Stroma copies a file for it, no half file is left in **Game Output**
- When Windows doesn't give Stroma its window, Stroma tries again for a few seconds, then says so and ends (#138). Before, it ran on without a window, only to be seen in the Task Manager
- The Mod view no longer fails with "This view couldn't be shown" when you pick another mod while its **Files** tab is open
- A launch no longer stops over a file that isn't Stroma's when it is the DLL of another copy of Stroma, installed and portable for example, that has the same game
- The Witcher 3: some merged scripts came out wrong without a word (#123). Two mods that change one number no longer give a third one, a line stays under the `if` it was written for, and a change isn't lost in what another mod made a comment
- The Witcher 3: two mods that each add a function or a variable of the same name show in **Conflicts**; before, one of them was dropped silently (#123). When a mod calls a function in a way that no longer fits, or two mods add the same call, Stroma tells you at the start
- After a start Stroma asked Nexus Mods up to five times for the same lists of yours (tracked, endorsed, content settings), as every part that needs them asked for itself (#134). Each is asked for once now
- **Show Updates...** with updates in several games did nothing once you had picked the game (#129)
- What you tick, like the mods to delete, isn't lost any more when you click beside the list (#129)
- Crimson Desert: after a game update that only moved things around in its program, the mods' packed files still reach the game (#110). Before, Stroma left all of them out until it had an update of its own. Found with game version 2.04, which works again too
- Skyrim 1.5.97 and older: Stroma took the game for version 1.0.0, so it said that SKSE, Address Library and other mods don't fit, and had no file to offer (#116)
- Skyrim 1.5.97 didn't start through Stroma: Steam showed "Application load error 3:0000065432" (#116). Other games that check their own program with Steam as they start can gain from this too
- A finished download, an archive just unpacked, a backup or a copied profile no longer fails with "Access is denied" when a virus scanner looks at the new file at that moment: Stroma waits up to five seconds for it

## [0.65.0] - 2026-12-28

### Added

- **New Mod...** makes an empty mod: in the **Mods** menu and in the mod list's right-click menu, where it lands above the mod you clicked (#116). Fill it in its window, or let a tool write into it
- **Choose Output Mod...** of a tool offers to make one for it, like **BodySlide Output** (#116)
- Skyrim: when TexGen or DynDOLOD is done, Stroma offers to turn what it made into a mod (#116). Run it again, and that mod gets the new version. Before, you had to find the folder and install it yourself. What a tool made last is left out while it runs again, so each result is whole. When DynDOLOD stopped halfway, Stroma says so before you use what it left
- Skyrim: when the game crashes and you have [Crash Logger](https://www.nexusmods.com/skyrimspecialedition/mods/59818), Stroma reads its log and names the mod it crashed in (#116). If the log only names mods that were at work, it says so and blames none
- Skyrim: the **Saves & Settings** view marks a save that was made with plugins that aren't loaded now (#116). The mark says which and where they are, and the right-click menu turns on what you have of them

### Fixed

- A file that a game or a tool makes elsewhere and then moves into the game's folder goes to Game Output, like everything else it writes (#116). Before, it landed in the real game folder, and could replace a file of the game there. Wrye Bash makes its patch that way
- Programs that a tool starts see your mods too (#116), 32-bit ones of a 64-bit tool and the other way round as well. DynDOLOD couldn't finish before: the program it uses for the distant objects saw the game without them
- A tool can start a program that one of your mods brings by its path in the game's folder (#116). Windows said it couldn't find it
- A tool sees at once what the programs it starts write or delete (#116). Nemesis failed with "Failed to output hkx file", as the file its converter had just made was there only for the converter
- Tools made with .NET Framework, as many older modding tools are, crashed at the start or didn't see your mods (#116)
- Tools written in Python see your mods' files on newer versions of Windows 11 (#116). They could open a file, but asking whether it exists said no
- Skyrim: LOOT set up by Stroma stopped with "the game was not recognised" the first time it ever ran on a PC (#116). If you see that, close LOOT and start it again, or take `--game-path` out of its arguments

## [0.64.0] - 2026-12-28

### Added

- Skyrim: mods that need SKSE say so when it isn't among your mods, before the game starts (#116)
- Skyrim: a launch tells you when more plugins are on than the game takes (#116). Before, only the Plugins view did
- The **Plugins** view marks plugins made for the old Skyrim and never converted, and plugins too new for your version of Skyrim (#116). Launching tells you about the new ones each time, as the game can't load them, and about the old ones once
- Skyrim: when SKSE or Address Library is missing or made for another version of the game, the question before the start can install the right one, or switch it on if you have it (#116)
- Skyrim: the **Plugins** view marks what LOOT's list warns of (#116): a missing patch, mods that don't go together, plugins that need cleaning. **Show LOOT's Messages** opens all of it in a tab, with the links. The list comes from LOOT's team, and Stroma looks for a newer one once a day
- An import from Mod Organizer 2 brings along the saves a profile has of its own (#116). Skyrim then keeps them in the profile, not in a folder that is only there while Mod Organizer 2 runs
- An import from Mod Organizer 2 brings your programs into the **Tools** view (#116), with what they are given and the mod their files go into. One that would write into Mod Organizer 2's own folders is named and left out
- An import from another mod manager ends with a report (#116): what needs a look, what didn't come along and why, and what did, each mod a click away. One message leads to it instead of up to six, and **Show Import Report** in the File menu opens it again later. It also names the mods that were in the other manager's list without their files
- Skyrim's `SkyrimCustom.ini` belongs to a profile's **Own Settings** (#116), also in an import. A profile that has none of its own plays with the shared one, as before

### Changed

- Long mod lists: launching and the **Explorer** view are ready several times faster (#116). With 1,000 mods and 73,000 files, that step takes 1.5 seconds instead of 6.5

### Fixed

- Skyrim mods packed for Mod Organizer 2's Root Builder: what is in their `Root` folder goes beside the game's exe (#116), also when the mod has other files next to it. Mods you already have are offered to be put right
- Mods from Mod Organizer 2 know the archive they came from (#116), so they can be installed again from it. Before, that was lost for archives in its downloads folder
- An import from Mod Organizer 2 gave up on a profile's settings when the game's own file was read-only
- Skyrim: updates of SKSE are only offered for your version of the game (#116). Before, the newest one was, which would have switched off every SKSE mod on an older Skyrim. Installing a mod that needs SKSE takes the right file too, without asking which
- Home names all the games Stroma can start with mods, not only two of them (#117)
- Undo and Redo in the **Edit** menu work in the **Plugins** view while another tab than the mod list is open
- The progress of an import no longer jumps back and forth while a large mod is copied

## [0.63.0] - 2026-12-28

### Added

- **Hogwarts Legacy** starts with mods (#114). Stroma puts packed mods, script mods for UE4SS and blueprint mods where they belong, and gives each profile its own saves and settings if you want
- The order of your mod list decides which Hogwarts Legacy mod wins, not the names of their files (#114). The Conflicts view shows what several mods have in different versions. Two mods with the same inner number, of which the game would load only one, both work
- Hogwarts Legacy's script mods are on when they are on in the list (#114), without `mods.txt` or `enabled.txt`, and go where your version of UE4SS looks for them. A mod that needs UE4SS says so when it isn't there
- Hogwarts Legacy mods that are an `Engine.ini` or `Input.ini` work without copying anything over your own (#114). Several are put together, and the Conflicts view shows the settings they disagree about
- The mods you installed from Hogwarts Legacy's own menu, or put into its folder by hand, show at the top of the mod list with where they are from (#114). They count in the conflicts, and you see when the game knows of a newer version. Each can be moved to Stroma, and back

### Changed

- A mod shown from somewhere else, such as with **Show Conflicts**, is in the middle of the view with its conflicts below it, not at the edge

### Fixed

- Cyberpunk 2077 could start without its mods though Stroma had them ready: Windows sometimes used its own DLL instead of Stroma's in the game's folder. Stroma's has another name now (`hid.dll` instead of `powrprof.dll`), also for The Witcher 3, and the old one is taken out by itself
- Loaders like UE4SS, which put off their own start until the game runs, start when they are a mod in Stroma. Before, they were loaded and did nothing

## [0.62.0] - 2026-12-28

### Added

- **The Witcher 3: Wild Hunt** starts with mods (#113). Stroma puts mods' folders where they belong, tells the game their order from your list, and gives each profile its own saves and settings if you want
- The Witcher 3's scripts are merged by Stroma itself before the game starts, without Script Merger (#113). Where two mods change the same lines, the lower one wins, and the Conflicts view shows the place. A result Script Merger made before stays in use
- Script mods made for an earlier version of The Witcher 3 get what has changed since (#113): not only those from before the last update, but also those for 4.04 and for the classic 1.32. Many work without an update of their own. Stroma says where a mod and the game's updates changed the same lines
- Lines that a The Witcher 3 mod wants pasted into `input.settings` or `dx12user.settings` are added at the launch, where you have nothing for them yet (#113). A copy of the file as it was stays beside it
- The keys and menu entries of several The Witcher 3 mods are put into the game's lists together (#113)
- The mod list and the launch say which The Witcher 3 mods change something in the scripts that neither the game nor another mod has (#113): mods made for an earlier version, or a patch for a mod you don't have. The game switches those off without a reason
- A The Witcher 3 mod whose scripts need the Script Extender or another program that isn't there is told before the start (#113). In the game, one such mod switches off others too
- The tables in The Witcher 3 mods' bundles (`.xml` and `.csv`: items, effects, weather) are merged too (#113), so several mods can change one. Where two change the same line, the lower one wins, and the Conflicts view shows it
- The Conflicts view shows which of The Witcher 3's packed files several mods bring in different versions (#113): models and the like, textures and the interface's pictures, and texts, with what each says
- When The Witcher 3 switched mods off by itself, Stroma names them once the game has ended (#113)
- An import from Mod Organizer 2 brings a profile's own settings along, and the order The Witcher 3 had its mods in where it differs from the list (#113). Mods that were off in the game's own list come in switched off, and Stroma names them

### Fixed

- A mod's DLL that lies in the game's folder too, as the same file, isn't told as not loaded any more

## [0.61.0] - 2026-12-27

### Added

- Crimson Desert mods can take entries out of the game's tables, and replace, remove or merge single items of a list (#50). Before, such changes were left out. Where one mod removes an entry another one changes, the Conflicts view says so
- A Crimson Desert mod that says it needs the DLC isn't used without it, and the mod list and the start say why (#111). In a pack, only the modules that need it are left out
- Crimson Desert mods can change the interface's pages with `.html.patch` and `.thtml.patch` files (#111), so several can change one page. Before, such files weren't used
- What a Crimson Desert mod's author says about other mods counts (#111). An add-on isn't used while the mod it is for is off or missing, and the mod list and the start say so. A new mod is put above or below the mods its author names, and the mod list warns where the order is another one, or where two mods that don't work together are both on. The mod's menu puts it right, or ignores it

### Fixed

- Crimson Desert mods that keep their name, version and author in a `modinfo` block, or in a file with comments, show them after an install (#111)
- A Crimson Desert mod whose changes are in a file called `mod.json`, `manifest.json` or `modinfo.json` keeps them when it is installed (#111). Before, the file was taken for its description and removed
- Crimson Desert mods whose JSON files lack a comma, or have line breaks in a text, work (#111)
- Crimson Desert mods without a description file show the version, author and description from their own changes, where nothing else says them (#111)
- Older Crimson Desert mods that list each byte patch with its file work (#111)
- Of a Crimson Desert mod's patches that replace each other, only the first is used, as its author means it (#111). Before, all of them were
- A Crimson Desert mod's file that its author always wants used isn't offered as one of several to choose from any more (#111)
- Goods that Crimson Desert mods add to a shop are sold there with the DLC too, when only the DLC has them (#111)
- A one-of-a-kind item that mods add to more than one shop is one of a kind in one of them only, as in the game (#111). The others sell it as an ordinary item
- Lists in Crimson Desert's files that several mods add to, sockets for one, say how many entries they really have (#111). Before, the number was that of one mod
- Two Crimson Desert mods that each bring the list of characters' action packages work together (#111). Before, only the last one's was used, and the other's characters could lack their actions
- Voice and sound mods for Crimson Desert that bring their sounds alone play them in full (#111): combat and effort sounds of another length than the game's could be silent or cut short. Several such mods work together, also where one brings sound banks of its own
- Crimson Desert mods made before game 2.04 that change a character's look work again (#111). The parts get their new names, and the eyebrows and eyelashes the update took off the heads come back, matching the head
- Models, animals, mounts and shared sounds that game 2.04 renamed or moved are followed to their new places (#111), and so are textures that a mod's materials name. Before, only textures and text files were
- Graphics mods for Crimson Desert that would crash the game while it loads, as they were made for another version, don't any more (#111): their settings are used in the game's own files, and the start says so
- Textures for Crimson Desert that a program took out of the game's packs without correcting their headers no longer turn to noise (#111)
- A Crimson Desert plugin whose author packed the whole game folder with it no longer brings old copies of the game's own files (#111). Install such a mod again
- Byte patches in a form that no longer works since a game update say so, instead of only that they don't fit (#111)

## [0.60.0] - 2026-12-27

### Changed

- Several Crimson Desert mods that each bring a whole copy of the same game table or text file work together now (#107). Before, only the lowest one counted. Each change goes into the game's own table: where two mods change the same value the lower one wins, and everything else of both stays. The Conflicts view names the entry and the value
- A copy of a table that was made for an older version of Crimson Desert isn't given to the game any more, and Stroma says which mod needs an update
- Crimson Desert mods that name conditions the game has since dropped work in full (#98): all of Useful Loot's drops, the shops of Boss Gems (Immersive Edition), and mods that change dye colors
- When two Crimson Desert mods add a different new item under the same number, only the second one's item and what sells or uses it is left out, and the message at the start names both mods

### Fixed

- Every update of Stroma left its earlier DLLs in the user data for good. They are cleared at a start now, except those a game still starts with
- Crimson Desert script mods that look for their own folder while the game runs find it (#79): Loading Screen Character Idle shows its random idles. What such a mod writes there never changes the mod itself

## [0.59.1] - 2026-12-27

### Fixed

- The Witcher crashed at every start once a run had written a log (its own, or DXVK's) into Game Output. A program whose current folder is one of the game's own subfolders didn't find the game's files there by their relative names as soon as Game Output had that folder too.
- A folder no mod adds to showed the game only what it had written there itself, and nothing at all of its own files, once it had written or deleted something in it.
- When Game Output can't be written (a full drive, say), a game replacing one of its own files gets an error. Before, the file in the game's folder itself was replaced.
- A game whose Steam overlay you turned off doesn't get it through Vulkan either, as The Witcher did with DXVK (#106)

## [0.59.0] - 2026-12-27

### Added

- The status bar takes a soft color from the game's artwork while one of the game's tabs is open (#104). Tabs without a game keep the usual one. **Games: Status Bar Color** in Settings turns it off, and so does the status bar's right-click menu
- Stroma looks for updates of your mods by itself, once you turn on **Mods: Check for Updates** in Settings (#81): once a day for every game, while it is open and no game runs. One notification says which games have new ones and takes you there. What you have been told of, or have seen in the list, isn't told again

### Changed

- Adult mods and collections show only when your Nexus Mods account shows adult content, and their pictures only when it doesn't blur them. This goes for the Downloads view, a mod's page and the install dialog too. The Nexus Mods tab says how many are hidden. Mods you have installed always show
- Mods with an update come first in the Downloads view, however it is sorted
- Stroma doesn't look for its own updates while a game runs. It does once the game has ended

### Fixed

- In the Files tab of a mod's page, the file that is its update is marked. Until now none was
- Auto Update installs a second update of the same mod too, without a restart of Stroma in between
- **Import Backup...** always offers your libraries. Right after a start, from the command palette, the list was empty
- Importing a backup of a game with Mods Outside Stroma on says so when its mods couldn't be made ready for that, with the reason and Try Again. Until now only the log had it
- A game whose Steam overlay you turned off in Steam no longer gets it when Stroma starts it (#106)
- Crimson Desert mods whose changes Stroma passed over without a word now work: those that change a single table and say so in a shorter form (Immersive Private Storage, Grey-0 Fast Production)
- Crimson Desert mods that change the DLC's own shops, items and storage work (Equipment Storage, Specialized Bags): each change goes where the mod means it
- More mods that add items, bags and shop goods work in full (#98): Specialized Bags adds all of its bags with what they do, Alden Shop its shop, Calphade Food Shop all it sells
- Mods that change a character's skeleton or animations by name change the right field. Stroma took some of those names for others
- Crimson Desert mods made of byte changes work again when the game now keeps the same data in another order (Unlimited Dragon Flying, Deep Wells). A change
  that no longer fits is left out instead of being put in the first place that looks alike
- Mods that change single values of the game's XML files by name work (Pywel Follow Camera)
- Large mods that add weapons with skills of their own work in full (Stormsteel Crystal), and so do those that change missions (Quest Givers On Map)
- Mods that add or change buffs work (Boss Gems), and so do those with conditions for when an item can be used or shown (Lace Veil), with renamed items, or
  with texts under their full path
- Shops that mods add goods to keep the game's order, first what they sell to you, then what they buy, and new goods no longer count as something you sold
- Many more names mods use for the game's data are known (Pack Leader, Pirate Bounty Markers, Assassin Katana, Ring of Wonders, Trust100), and clothes from
  Frenoa's mods show all of their parts
- A mod made for an older version of Crimson Desert is called that, and one with nothing Stroma knows is named. Until now the first was said to be missing a file, and the second got no word at all

## [0.58.0] - 2026-12-27

### Added

- Settings has a table of contents, as VS Code's (#35): the categories on the left, a click brings one to the top, and it follows as you scroll. Each category has its heading. In a search it shows how many settings each has, and a click shows only those

### Fixed

- Many more Crimson Desert mods that add items, outfits, characters and loot work (#98): Frenoa, Venus Carmine, White Pearl Outfit, Virtuous Treaty, Assassin Katana 1.2, Refinement and Pack Leader now add all they bring, Useful Loot all but 40 of its drops, which name conditions the game no longer has. Mods that change cooldowns work too. What Stroma can't place is still left out and named, never guessed
- Mods Outside Stroma gets your mods ready before it switches on (#83). Until now a game started from Steam right after could run without its mods, or with an older list of them. A launch or Play Vanilla begun meanwhile waits until it is done, and can be cancelled while it waits. When the mod list can't be read, it says so and stays off

## [0.57.0] - 2026-12-26

### Added

- The Conflicts view shows what is left after merging (#103). In Crimson Desert several mods' changes to one file are put together, and until now such files never showed. Where two mods change the same thing in one, the file is there now, and under it each such place: what the game gets, and what the other mod says. Files whose changes all fit together still don't show. Two mods that bring the same game file under different paths are a conflict now too
- Stroma says before Skyrim starts when mods aren't made for your version of the game (#99): SKSE itself, its plugins, and Address Library. Until now they stayed out of the game without a word, or SKSE asked in a box of its own. You see each one with what it is made for, a click opens the mod, and you can play anyway: then it isn't asked about again. After a game update they are in the same question. In the mod list they have the warning flag, and **Doesn't Fit the Game's Version** in the filter menu finds them

### Fixed

- When two Crimson Desert mods add the same new entry to an XML file, the lower one in the list wins, as everywhere else. Until now the upper one did
- The question before a launch from a folder that isn't as Steam installed it showed a turning circle, as if something were still going on

## [0.56.0] - 2026-12-26

### Added

- The Nexus Mods tab shows its mods in pages: All Mods, Updates, Tracked, Endorsed and Download History each stay at the page you left them at, also after a restart. The bar below has the pages, a jump to any of them, and how many mods each has: 80, or 20, 40, 160 or No Limit. A search goes through all pages. Page Down on the last card turns the page

### Changed

- The tabs of a mod shown on the right have the order of the mod's window: Files, Conflicts, Nexus Mods, Notes. It still opens at Conflicts

### Fixed

- In a very narrow window the Nexus Mods tab's Filter and Sort buttons were cut off

## [0.55.0] - 2026-12-26

### Added

- Showing a mod no longer takes you to the mod list (#101): **Show Mod**, a double click or Enter in the conflicts, and the same in Downloads, Explorer, Plugins, Tools, Nexus Mods and collections open it on the right, and your tab stays as it is. There it can be switched on and off and moved, with its place in the mod list, its conflicts by the other mod, its files, its Nexus page and your notes. **Go to Mod List** is beside it wherever you want the full list
- **Open to the Side** (`Ctrl+Enter`) in the mod list shows a mod on the right (#85). A click never opens it, but while it is open it follows the mod you select
- `Alt+Left` and `Alt+Right` also go through the mods shown on the right
- The window shows only what the open tab is about (#102). On Home, Release Notes, the guide and Stroma's own files the side bar and the right card close, and the status bar, the menus and the shortcuts let go of the last game. Opened there, a view says that no game is open and has a button back to your last one. Stroma remembers whether you want them open on those tabs, apart from your games' tabs. `Ctrl+P` finds your games there
- **Collapse All** turns into **Expand All** once everything is collapsed in the Conflicts, Saves & Settings and Explorer views too, as it does in the mod list

### Fixed

- A mod's Conflicts tab said that no other mod has its files while the conflicts were still being read or couldn't be read, as for a game that isn't installed. It says so now
- The Manage button of an opened download did nothing with its view in the side bar or the panel

## [0.54.0] - 2026-12-26

### Added

- Cyberpunk 2077: REDmods are loaded (#95). Stroma runs the game's own REDmod tool for the ones that are on, in the order of the mod list (the lowest wins, and _Always Win Over_ counts first), and starts the game with them. It takes up to half a minute after a change to them and nothing after that, and writes nothing into the game's folder. A REDmod the tool can't use is left out and named with the reason, and the others are loaded. Needed is the free "REDmod" DLC; REDmods with scripts also need "REDmod 2.5 Deploy Fix" from Nexus Mods, as the game's own scripts for them are broken since version 2.5
- **Set Up in Steam** puts what a game's mods need into its Launch Options in Steam, so nothing has to be copied: Stroma's line for Skyrim, and `-modded` for Cyberpunk 2077 once it has REDmods. Stroma shows the Launch Options as they are and as they will be, and asks; Steam then restarts, never while a game runs or updates. What is in there already stays, and when all of it is there nothing is touched. **Take Out of Steam** undoes it, and removing the game from Stroma or uninstalling it offers it too. Doing it by hand is still possible

### Fixed

- The Witcher didn't start ("Application load error 3:0000065432") with a mod that brings its own `witcher.exe`, as Rise of the White Wolf does: Steam's copy protection found the mod's file where it looks for its own. The game's own exe is used now, for every game that is started by its exe, and the launch names the mod. Of that mod only the new mouse cursors stay out
- Deleting several files of Game Output names them in the question, instead of only counting them

## [0.53.0] - 2026-12-26

### Added

- Saved games from Nexus Mods can be installed, for every game (#91). They go into the profile's own saves and never among those the game uses without Stroma; a profile without its own is asked first. A save that has the name of one of yours gets the next free slot or name, so none is replaced
- Conflict rules: let one mod always win over another, whatever their places in the list are, for all files, a folder or a single file (#89). _Always Win Over..._ in the Conflicts view and the mod list opens a window that shows which files change before you add the rule. Rules belong to the profile and can be undone. Who wins inside archives (_Let This Mod Win_) is such a rule now; the winners picked so far are kept. Going back to an earlier version of Stroma loses the rules once it saves the mod list
- A Conflicts tab (the button at the top of the Conflicts view): every two mods that share files, who wins and why, by folder, with a search. Above them all conflict rules, each with what it does now. Import Rules from Another Profile and Clear Rules are in its menu (#89)
- Stroma says when a rule stops working because a mod or its files are gone, and when a rule still decides after you moved a mod. Mods with rules have a flag in the mod list (#89)
- Crimson Desert: a mod with several `.json` files that change the same things (`cost_25pct`, `cost_50pct`) asks which one to use, instead of using all of them (#96). With more than one such choice in a mod, one of each kind can be on. The gear beside its name changes it later. Mods that are already installed stay as they are until you install them again

### Changed

- An archive that was downloaded for another game asks before it is installed into the open one
- Installing a collection asks about its optional mods in one list with ticks, not one after the other

### Fixed

- Updates: the new version is written to the disk in full before the old one makes room, so a power cut in the middle no longer risks half a `Stroma.exe` (#94). What an interrupted update leaves behind is removed at the next start, or when Stroma is uninstalled
- Crimson Desert: a mod whose `.json` file has changes to the game's tables beside changes to other files' bytes, or an empty list of those, only got the second kind, and nothing said so. Both are made now (dye and weapon packs had this)
- Crimson Desert: when a mod's new item can't be added, its other changes no longer put that item into shops, recipes or enemies' hands, where the game would look for something that isn't there. The launch says which item it is about
- Crimson Desert: more mods can add their items: names given in parts (`item_name.index`) are understood
- A mod whose files are put together from several folders keeps every readme; one of the same name was lost
- Skyrim: what LOOT or the game changes in the plugin list is taken over also when Stroma was closed meanwhile
- A download that was paused, or cut off when Stroma or the PC went down, is there again at the next start: **Resume** goes on from where it stopped, **Cancel** deletes what came of it
- **Mark as Tool** with **Nowhere** gives the mod its files back as its archive has them, when they had been put in order for the game. What the tool wrote or changed stays
- An update of a mod that comes with variants or modules for the first time asks which to use; it went in without a word
- Cancel in the question about deleting something for good is no longer followed by an error
- An import from another mod manager that was stopped says how many of the mods copied so far need fixing
- Screen readers: the tabs are read as a list of tabs, a list's column names as its header row, and the status bar no longer as an announcement

## [0.52.0] - 2026-12-26

### Added

- Crimson Desert: mods that come as prebuilt packs (`0036\0.pamt` with `0.paz`) work (#50). Their files are taken out of the pack when they are installed, so they merge and show in Conflicts like any other mod's; a translation that brings changed copies of the game's packs gives only what it changed. A mod made of tables from before the game's version 2, which the game no longer reads, says so instead of counting as working
- Crimson Desert: more of the changes to the game's data tables that mods come with are made: adding to a number, several items at once in a list, lists put together, new records written out in full, and changes to every record that is like this or that (items of one type, characters by name)
- An archive that holds several archives (`Black.zip` and `White.zip`) asks which one to use, as one with a folder for each version does; those that go together become the mod's modules. For every game (#92)

### Fixed

- Crimson Desert: launching with a mod that changes thousands of values in the game's tables is several times faster (a refinement mod with 31,000 changes: 84 seconds before, 19 now). Changes to every character at once are checked side by side (a trust mod with 336 of them: 17 seconds)

## [0.51.1] - 2026-12-26

### Added

- The question before something is deleted for good because the Recycle Bin doesn't take it has **Do not ask me again**. The setting Files: Confirm Permanent Delete brings it back. Saves and whole games are still asked about every time
- Mods that an earlier version put where the game doesn't look are found when you open a game, and **Put Them in Place** moves their files, without installing them again. Mods you sorted or changed yourself are left alone
- The Witcher: your mod list now decides between files of the same name in different folders. The game finds its files by name alone, so until now it picked one itself and Stroma showed no conflict. It gets the one of the mod further down the list now, and Conflicts shows where the others have theirs. Look through your order once: a large pack at the bottom wins over the single mods above it

### Fixed

- The Witcher: a mod's `Scripts` folder with compiled scripts goes to the game's own (`System\Scripts`), and the sources that come with them stay out of the game

## [0.51.0] - 2026-12-26

### Added

- Clean Up says why Stroma needs a clean game folder, and lets you choose: tick the files, then Move to Found Files, Move to Game Output (the game gets them through Stroma from then on; a copy stays in Found Files), or Delete for Good for a fresh start. Files from Vortex, logs, settings without a mod beside them and what looks like a save start unticked, and saves are never deleted
- Found Files, at the bottom of the Explorer: what Clean Up took out of the game's folder, by day. Put Back returns a file, or a whole clean-up, to where it was, and asks before it replaces anything there; the copy in Game Output goes unless the game changed it since. Make a Mod and Delete are in the menu. It shows only for a game that has some, and Show Found Files is in the game's menus
- A mod list is a document now, as a file in VS Code: a change to it (order, on and off, separators, parts, who wins) puts a dot on its tab, **Ctrl+S** saves it, and closing the tab or Stroma asks first. Don't Save brings the list back as it was. Launching the game saves it; a start from Steam plays the list as it was last saved. Installing, renaming and deleting mods isn't undone by it, and after a crash the changes are still there. File > Auto Save Mod Lists saves every change at once, as before
- Save, Save All (Ctrl+K S) and Revert File in the File menu, for mod lists and files
- Skyrim's mods also play when it is started from Steam: the plug on its picture (Mods Outside Stroma) copies one line for its Launch Options in Steam and opens them there. Steam then starts it through Stroma, with SKSE and its main profile. Switched off, or for Play Vanilla, the line starts the game as it is
- Get Started, after the first start's welcome and in the Help menu: three short steps to a first modded game (add it, get a mod or bring your Mod Organizer 2 or Vortex setup, play). A step is ticked when it really happened, and Skip for Now closes the page at any time
- The user guide inside Stroma (Help > Guide), without internet: its pages open in a tab, links turn the page, and Go Back returns to the one before
- The guide in the Command Palette: type a word such as "conflicts", and up to three pages of the guide that are about it show under the commands. Help > Search Guide... searches all of it
- Storage lists the backups made with Back Up... from now on: import one again, show it in File Explorer, or take it off the list
- Import from Another Mod Manager..., in the File menu: brings in a setup of Mod Organizer 2 or Vortex. Its mods are copied with their versions, Nexus Mods pages and your notes, each profile keeps its order, separators, what is on and the order of its plugins (Skyrim), and Mod Organizer 2's Overwrite folder comes along as a mod. The other manager's files stay as they are. Importing again copies only what is missing. When you add a game one of them has mods for, Stroma says so
- Skyrim Special Edition: Launch starts it through SKSE when the profile has SKSE as a mod, and follows the game until it ends; without SKSE, the game itself starts. Mods' files go where the game looks for them, those packed without a Data folder too: when an archive starts inside Data, all of it goes there, as in Mod Organizer, while ENB's, ReShade's and other DLLs stay beside the game's exe
- An archive with a folder for each version of a mod ("Red", "Blue"; "16% Faster", "20% Faster") asks which one to use, for every game: as its variants, which can be changed later without installing it again. Folders that go together are its modules. So far that worked for Crimson Desert only
- The Witcher: folders of a mod's own (`zzz_DM_Mod`, `Misc Fixes`) go into Data or its Override folder, as their pages say, and more kinds of loose files (quests, cutscenes, voices, adventures) have their place. ReShade's presets and shaders go beside the exe, also for Cyberpunk 2077
- A ReShade preset goes beside the game's exe whatever its name is, for every game
- Crimson Desert: mods packed side by side in one archive become its modules, each on or off; folders of pictures beside a mod no longer keep it from being used; files for the DLC (`mods\dlc_01\...`) reach the game; and what belongs to a plugin by its name (`Transmog_names.tsv`) goes with it
- What a mod manager or a computer leaves in an archive (its `fomod` folder, `meta.ini`, `__MACOSX`...) no longer counts as a file the game doesn't use, nor as a conflict
- Plugins, a view for games with plugin files of their own (Skyrim's .esp, .esm and .esl): each profile has its own order, changed by dragging, Alt+Up and Alt+Down, and each plugin is on or off; Undo works for both. A new plugin goes before those that need it. One whose masters are missing, off or loaded after it is marked, and its right-click menu puts that right. The game gets the profile's list; its own Plugins.txt stays as it is
- Installing a mod asks first when it needs other mods that are missing or off (#90): one list of them, with what those need in turn, each with a tick to take away. Install brings them in before the mod, in the order they have to load; a mod its author calls optional starts without a tick. A mod manager's or an ASI loader's work is Stroma's own and isn't asked for. Mods a page lists only for a patch, for one version of the mod, or in a list no one needs all of (a patch collection's) aren't ticked
- Skyrim: the Conflicts view knows the files inside the mods' archives (.bsa). The archive of the plugin that loads later wins, and a loose file wins over every archive, as in the game. A file's right-click menu turns it round: Load A.esp After B.esp
- Skyrim's tools set themselves up: LOOT, SSEEdit, DynDOLOD, TexGen, xLODGen, BodySlide, Outfit Studio, Nemesis, Pandora, Synthesis, Wrye Bash and others get their name and arguments when they are installed as a mod or added in Tools, and those that must stay out of the game's folder do. Add Tool... offers the ones already installed on this PC
- An archive that holds a program and nothing for the game is offered as a tool, for every game: Install as Tool keeps its files out of the game and adds its program to Tools. A tool updated from its archive stays one, without a question
- Tools: one whose program isn't there any more is marked, and `%GAME%` in a tool's arguments stands for the game's folder
- Skyrim: when a tool such as LOOT, or the game's own menu, changes the plugin list, the profile's Plugins take it over. A notification says what changed and has Undo
- Ctrl+Z and Ctrl+Y work in the Conflicts view too
- Ignore Conflict (#84), in the right-click menu of a file in the Conflicts view and a mod's window: that file between those mods no longer shows there, nor in the mod list's arrows and separator counts. The game still gets the same mod's copy. Show Ignored Conflicts (the eye in the view's title, there once something is ignored) shows them dimmed, to look at or to stop ignoring them. Kept per profile, in its load order file
- Menus: Browse Nexus Mods in View; Storage, Back Up All Games, Import Backup and Preferences in File; Check Game Files and Mods Outside Stroma in Run; Browse Nexus Mods and Open Game Settings in a game's right-click menu on Home. Import Backup is in the command palette too
- The Output view's list has a log of each game besides Stroma's: what its last run did with the mods (what loaded and what didn't, which mod's files it opened), as it happens while it runs. A tool that sees the mods writes there too
- Delete deletes the selected files in the Game Output window, asking first as its menu does
- Downloads: several rows can be selected (Ctrl, Shift, Ctrl+A), and installed, updated or deleted at once; Del deletes.
- Alt+Up and Alt+Down move the selected mods up and down the load order (also in the menu's Move To), and a tool in Tools.
- Explorer, Conflicts and Saves & Settings: several rows can be selected (Ctrl, Shift, Ctrl+A); their menus and Del act on all of them, with one question.
- Home and Storage work with the keyboard: arrows, Home, End, Page Up and Down and letters go to a game, Enter opens it, Tab goes on into the active one's buttons only. A double click in Storage opens the game, Del removes it.
- Find (Ctrl+F) works in every tab and view, not only the mod list: in the search box of Downloads, Collections, the Nexus Mods tab, Settings, Keyboard Shortcuts and Output, and with a find box in a mod's page, a collection's and the release notes
- A crash of Stroma's core leaves what went wrong in the log
- A screen reader is told where a moved mod went
- A download can be paused and resumed, and goes on from where it stopped
- What fails says which mod or game it was, with Retry and Show Output: downloads, backups, moving a game, importing a backup and signing in
- A mod you install is turned on in the profile you install it in; in the others it starts off. The new setting "Mods: Enable New" leaves it off, and the notification then has Enable
- An install names the mod, shows how far it is, can be cancelled, and has Show in Mod List; the mod is selected in the list
- Installing a collection is one progress ("Installing Night City: Cool Mod (12 of 87)") that Cancel ends; what couldn't be installed is named, with the reason and Retry
- Closing Stroma while something still runs asks first
- While a game runs, its card says whether its mods really came in; when they didn't, it says so, and a notification at the end has Launch Again and Show Output
- A game or tool that ends right after its start with an error says which, with Show Tool and Show Output
- Tab keys, as in VS Code: Ctrl+Tab lists the tabs used last until Ctrl is let go, Ctrl+PageDown and Ctrl+PageUp go to the next and the previous tab (a mod window's own there), Alt+1 to Alt+9 and Alt+0 to a tab by its place, Alt+Left and Alt+Right back and forward, and Ctrl+Shift+T opens the tab closed last again.
- F6 and Shift+F6 move the keyboard through the parts of the window, F11 fills the screen, Ctrl+= and Ctrl+- zoom the window (Ctrl+NumPad0 resets it; the zoom is kept), and F3 and Shift+F3 go through the matches of Find from anywhere in the list or the page.
- Right-click menus where there were none: in a view's empty space (New Profile..., Add Tool..., Install Mod from File..., Refresh), in every text box (Cut, Copy, Paste), on notifications (Copy Text), in the Output, and on a file's tab (Copy Path, Copy Relative Path, Reveal in File Explorer).
- Ctrl+C in a list copies the names of the selected rows.
- Names that are cut off show whole in a tooltip, tabs and their close buttons have tooltips, and tooltips show for the keyboard as well.
- Notifications can be reached with the keyboard: Notifications: Focus Notification Toast, and Ctrl+Shift+A for the newest one's first button.
- Downloads and the mod list have Sort By in a menu: Downloads by name, newest or size (the row shows the date or size), the mod list also in View > Sort Mod List By, with Load Order to go back.
- A downloaded file has its own right-click menu on its mod's page: Choose Files..., Reveal in File Explorer, and Delete for that one archive.
- The sections of Collections can be hidden and stay folded, and the searches in Nexus Mods and Collections stay while another tab or view shows.
- Duplicate Profile..., Rename Profile... and Delete Profile... in the Command Palette.
- Empty views offer what to do next as buttons: Browse Nexus Mods, Install Mod from File..., Open Mods Folder, Change Downloads Folder..., Add Tool....
- In the Command Palette: Set Log Level..., Refresh Explorer, Collapse Folders in Explorer, Open Mods Folder, and Welcome, which opens the first start's pages again (also in Help).
- A mod's files can be worked on in its window as in VS Code's Explorer: New File, New Folder, Rename (F2), Cut, Copy and Paste (from one mod into another too), Delete to the Recycle Bin, and Copy Path.
- What you changed in a mod shows: a letter on each file (M changed, A added, R moved or renamed), and a pencil among the mod's flags.
- Setting up 7-Zip for an install, and preparing the mods at a launch, can be cancelled.
- Downloads: Resume Paused Downloads, in the view's menu and the Command Palette, for one whose notification was cleared
- Dragging in the mod list moves every selected mod together; the label at the pointer says how many
- Mods can be installed at a chosen place: drag a download, a card of the Nexus Mods tab (rest on the profile's tab to get to its list) or an archive from Windows between two mods. A row there shows how far it is, or that it waits for the download from Nexus Mods, with Cancel
- Storage: a game dragged onto another library moves there
- A mod's files can be dragged into another folder of the mod in its window, several at once
- Undo for the mod list: Ctrl+Z takes back the last change (order, on and off, separators, parts), up to 50 of them until Stroma closes, and Ctrl+Y makes it again. Mods installed or deleted since stay so. After a big change, as Disable All, the notification has Undo
- The Conflicts view leads to the other mod: "Go to 'Gamma'" on a shared file, and on a loose file that loses, "Move Below 'Gamma'", which makes the mod win
- Previous and Next in a mod's window, with its place in the list as it shows (Alt+Up and Alt+Down)
- A mod's page shows its description from Nexus Mods before you install it, with Read More for all of it
- Update All Mods (Premium) in the Mods menu, the Command Palette and above the Nexus Mods tab's updates: a list to untick from, then one progress and one summary. The mods you changed are named in the list
- Check for Mod Updates, and the number of mods with an update on the Downloads icon
- Install Another Version... and Reinstall in a mod's menu: the versions still downloaded, then the page's others. A mod you put on another version is taken off Auto Update
- Choose Nexus Page... in a mod's menu, for a mod Stroma couldn't match: search for it or paste its link, then say which file it is, and its updates, requirements and description show. A mod folder copied from Mod Organizer 2 brings its page along
- Go to Mod (Ctrl+P) finds the game's files as well, and says which mod each one comes from. Enter shows the file in the Explorer view, the button at its end its mod in the mod list. The command is called Go to Mod or File now
- A collection's tab and a game's Nexus Mods tab come back when Stroma starts, as the other tabs do. Each is read when it first shows
- Show in Game Log in a mod's menu: the Output on the game's log, filtered to what the last run did with the mod
- Compare with 'Gamma' for a text file that several mods have (Conflicts and the Explorer view): both files side by side with what differs marked, as VS Code's diff editor. The mod's own file is at the right and can be changed; Alt+F5 goes to the next change
- Windows 11 offers its window layouts when the pointer rests on Maximize, as in other programs
- Files and folders from Windows go into a mod: dropped on its files in the mod window, onto the folder under the pointer, or copied in Windows and pasted there. The originals stay, files of the same name are asked about, and an update asks before it goes over them
- Fix Files... and Choose Files...: several files at once (Ctrl or Shift and a click), dragged into a folder together or left out with Space or the menu
- The start of support for Skyrim Special Edition. The check of its files knows what is official though Steam's record of the game doesn't have it: the Creations it downloads, and the Creation Kit with its script sources and logs

### Changed

- A game whose folder isn't as Steam installed it can be played: Play Anyway, asked once before its first start, puts your mods on top of what is there. From then on a start is never stopped, and only what is new in the folder is told. When another program's file is where Stroma's own goes, Play Anyway moves that one into the game's library folder. Clean Up is still there
- A game Steam has no list of files for on this PC starts all the same; it was refused
- Requirements on a mod's page: another mod manager or an ASI loader says that Stroma does its work itself; a mod the page names by an address (SKSE's own site, a Nexus Mods link) is recognised; and many more of the authors' notes are understood as optional ("Pick one", "for VR", "only when...")
- Go to Mod and Filter Mods are in the Edit menu, beside Find, instead of View
- Recount Sizes is no longer in a game's menu on Home, which shows no sizes; the Storage page has it
- A collection's mods say Open on Nexus Mods in their menu, as everywhere else
- Clean Up Unused Mods: a tick means delete, no longer keep. What an update left behind starts ticked, the rest doesn't
- The question before mods are deleted names ten and says how many more there are; with a long list its buttons were off the screen
- A folder of your own picked for a game's mods that already has files in it gets a StromaLibrary folder inside, as a whole drive does
- The questions before a game or a library goes name the profiles with their own saves, and say when files in Game Output go too
- Copying saves, and moving Game Output's files into a mod, ask only when something there would be replaced, and name it
- The top of the Nexus Mods tab looks like Home's: what you are looking at is the heading, with search and the Show, Filter and Sort buttons beside it, instead of three rows of controls. Show Hidden Mods is in the Filter menu
- Every list orders names the same way, numbers as numbers: "Mod 3" comes before "Mod 13" in Downloads, on Home, on the Nexus Mods tab, in the Explorer and among a mod's files too.
- Downloads, Collections and the Nexus Mods tab's cards work with the keyboard as every other list: the arrows, Page Up and Page Down move, typing finds a name, Enter opens, and Tab reaches only the active row's buttons.
- The search boxes of Downloads, Collections, the Nexus Mods tab and Settings: Escape clears them, Down goes to the results, and a button clears them.
- The Explorer selects and shows the file of the open tab, and Profiles the open profile's row, as VS Code's Explorer does.
- Mod list: Del acts on the selection only when the active row is in it, else on the active row, as in VS Code's Explorer. It used to delete what was selected, even far out of sight.
- Escape hides the notifications once nothing else uses it, as in VS Code.
- The mod list, Explorer, Downloads and Saves & Settings show what changed on the disk when Stroma's window gets the focus again, and after every game or tool, not only one that wrote files into Game Output
- Escape clears the Output view's filter
- Running work whose notification is hidden shows in the status bar, and with Do Not Disturb too; a click on it opens the notifications
- The same notification again takes the older one's place, as in VS Code
- A mod's Install, Download and Update buttons say Downloading or Installing while that runs, and Resume when it is paused
- Deleting, renaming and copying no longer hold the window still, and the status bar says what goes on
- A failed action's notification has Show Output
- Closing Stroma waits for a delete or a copy at work, and has Close Anyway when that takes long
- The box in the title bar searches the mods first, and the commands after a `>`; it says so on top, with the keys of both. The command palette lists the commands used last first, the others by name, and a gear beside each opens its keyboard shortcut.
- The status bar's items do something: the profile opens another one, the enabled mods the mod list, the game Home, and the plug turns Mods Outside Stroma on or off. The game's version, which only shows, no longer looks like a button.
- Escape on a right-click menu in Storage and in a mod's window closes the window too, as it does in Settings and Keyboard Shortcuts.
- Every question before files go to the Recycle Bin has the same button, Move to Recycle Bin, and says that they can be restored; Delete is left for what is gone for good.
- Help > About Stroma is a window with the versions of Stroma, WebView2 and Windows, and Copy puts them on the clipboard for a report.
- With a free Nexus Mods account the button says Download everywhere, opens the page of the very file, and the first time says how the file comes back to Stroma.
- An empty Nexus Mods tab says why: all mods are up to date, no mods match the filters, or nothing tracked, endorsed or downloaded yet.
- In a narrow window the mod list keeps room for the names; the other columns give way first.
- A mod's installer works with the keyboard as Windows' own dialogs do: the arrow keys choose in a pick-one group, which is one Tab stop, the focused option shows its picture, and Escape asks before your choices are lost.
- The same action has the same name everywhere: Delete for a mod (its window said Uninstall), Play Vanilla, Add a Game..., Remove Game from Stroma..., Choose Parts..., Duplicate, Rename and Delete Profile..., Reveal in File Explorer. Browse Nexus Mods is found in the Command Palette by that name.
- A click on a text file in the Explorer shows it, in a tab the next one takes; a double click or typing in it keeps the tab, as in VS Code.
- The status bar's Mods Outside Stroma says what it turned off, with a way back.
- An update of a mod whose files you changed always asks first: your changes are made to the new version as well (names, deletions and your own files too), or you take the files as the author made them. A mod on Auto Update waits for you then.
- Saves & Settings shows the time of files written today or yesterday, and the full date in the tooltip; Storage backs up all the games you selected.
- The window is named after the open profile and game in the taskbar and Alt+Tab, greyed buttons say why, and screen readers hear one name for each row.
- Files open in tabs of their own are open again after a restart, as profiles and Home are
- Update on several downloads with a free account asks before it opens a page for each
- Dragging in the mod list: a folded separator opens when rested on, the room under the last mod is the end, a filtered list says below which mod it goes, and a refused drop says why ("Sort by Priority to put it in order")
- Tools show a line where a dragged tool goes, and files dropped onto a file in Sort Files go into its folder
- The editor's tabs scroll when a tab is held at their edge
- Archives dragged over the window say which game and profile they would go into; other files say that they can't be installed
- A collection's mods are a list: select one with the mouse or the keyboard, and a click or Enter shows its page beside the collection

### Fixed

- Add Game's question names the library the game's mods really go into: with another one made its drive's default (Storage), it still said `StromaLibrary`
- Skyrim Special Edition is called so when it is added; it was "TESV - Skyrim", the name in its exe. A game that was moved since is recognized in Mod Organizer 2's and Vortex's setups by that name too
- With the lock turned off, a start cancelled in Steam left the game as running until Stroma was closed: its menu has Stop Waiting now, and Home says Starting
- What Clean Up takes out, and a backup's name, have your calendar's day; around midnight it could be the day before or after
- Undoing the move of mods that stood apart selects those mods again, not everything between them
- The game's version in a file's name stays in the mod's ("... - Game version 2.51")
- Searching the guide puts the page called just what you typed first
- A file whose name on Nexus Mods ends with .zip, .7z or .rar gives its mod a name without that ending
- Crimson Desert: a mod whose archive starts with one of the game's own folders (`character`, `ui`) and nothing beside it lost that folder at the install, and the game got little or nothing of it. Installing it again puts it right
- Crimson Desert: a mod with a prebuilt pack often brings the game's list of packs as an older version of the game had it (`meta\0.papgt`). Stroma laid it over the game's own list, which could keep the game from finding its files, and counted the mod as working. Neither it nor the packs reach the game now, and the mod says what is wrong with it
- A file Nexus Mods lists with a size of 0 bytes, though it has more, can be downloaded; Stroma refused it as damaged
- A question in the quick pick at the top (which file, which game, which mods to install with it) that another one takes the place of counts as cancelled. What waited for its answer could stay waiting until Stroma was restarted
- Games start faster with many mods, and open files faster while they run: Stroma's file system went through its whole list of modded files at every file the game opened. Skyrim with 51 mods (11,600 files) now takes 4 seconds to its window, before 14
- A mod list with thousands of files in one folder opens its Conflicts and Plugins views, and launches, many times faster
- A mod's installer in Skyrim finds the mods it asks about: patches for mods you have are chosen beforehand, as its author meant. It looked for their files in the wrong folder and never found them. A plugin that is off counts as off
- An installer's files land where other mod managers put them: a file with no destination, or only a folder, keeps its own name there, and `.` is the folder itself
- An installer in which nothing is chosen says so and can't be finished, where it installed a mod without files before, and the keyboard starts at its first choice
- Zip archives packed with LZMA, XZ, PPMd or BZip2, as 7-Zip can, are installed too
- Lists to tick (what a mod needs, Update All Mods): the arrows go into the list, where Space ticks and unticks; before, that took the mouse. Tab stays in the box
- A mod's installer: Enter goes on to the next step, or installs. It picked the step's first option before, even with another one chosen
- The Explorer's "..." button opened an empty menu, and the Conflicts, Tools and Collections views' offered the Mods view's entries: views with nothing of their own for it have no such button now
- Keyboard Shortcuts: a command without a shortcut had Add Keybinding... twice in its right-click menu
- Reveal in File Explorer is off for a mod whose folder is gone
- Launch and Play Vanilla are off in the menus of a game that isn't installed
- Installing, updating, deleting or moving mods stays with the game and profile it was started in. Opening another game meanwhile sent the rest there: a finished download was installed into the wrong game, and the window could go blank with "500 Internal Error"
- Install on a "Downloaded" notification puts the mod into the game it was downloaded for, whichever is open by then
- Installing several mods at once tries every one: an archive that fails no longer keeps the others out, and one message at the end names those that failed and why, with Retry
- The questions of mods installing at the same time wait for each other. The second one's window took the first one's place, and that mod was never installed
- Installing or updating a collection stays with the profile it was started in; opening another one meanwhile had the mods turned on there
- Updating a collection keeps each old file on until its new one is in, and records the revision only once all of it is. With a free account, or when a download failed, all its changed mods went off and the update counted as done
- A collection's mods downloaded with a free account go in as they arrive, with the collection's choices, turned on and in its order. Its page says how many are in ("12 of 100 mods in this profile"), with Continue and Finish Without the Rest
- A game set up again in a new library can be launched when its earlier library, now gone, left Stroma's DLL in the game's folder. Stroma took it for a stranger's file, which Check Game Files then didn't find
- Updating a mod keeps the old version in its place until the new one is in. When something held the new files (a virus scanner), the mod was gone from the list, its old version in the Recycle Bin
- Saves that are replaced by copied ones go to the Recycle Bin; they were gone for good. A save that is a folder is replaced whole, not mixed with the one there
- Move Them into the Shared Saves deleted a profile's own saves for good when the shared place had no folder for that account (Crimson Desert, on a new Windows or another Steam account). They are moved now, and nothing of a profile's own is deleted past the Recycle Bin
- Own Saves turned on before Crimson Desert first ran on this PC hold from the first run on; that run went into the shared saves
- Own Saves and Own Settings started with a copy turn on only once all of it is copied
- The mod's files that Game Output's replace go to the Recycle Bin
- What an install that was cut short left behind can no longer end up in the next mod
- Renaming a mod could close Stroma when a tool's path has letters like é or я
- The Witcher, and 32-bit tools started with a game's mods: a file saved by writing a new one and renaming it over the old went into the game's real folder, over the game's own file. It goes to Game Output, or to the profile's own saves, as with 64-bit programs
- Uninstalling with Delete Library deletes only what is Stroma's, to the Recycle Bin. It deleted everything in that folder for good, your own files too
- Removing a game that fails half way leaves it in Stroma, to be opened or removed again; its mods could stay on the disk where nothing showed them
- A game added again finds the downloads that were kept when it was removed, instead of coming back as "Cyberpunk 2077 (2)" without them
- Forget Library... takes Stroma's DLL out of the folders of games that played its mods outside Stroma, and says which. They went on loading them
- What the Recycle Bin refuses (larger than it, or on a network drive) can be deleted and updated: Stroma asks whether to delete it permanently, as VS Code does. It could neither be deleted nor updated
- A mistake in a mod's Mod.toml no longer loses its notes, page and parts at the next change: Stroma leaves the file as it is, flags the mod and has Open Mod.toml in its menu
- Two games whose mods have the same number on Nexus Mods no longer show, or install, each other's files, names and descriptions
- Moving a game to another library keeps its open Nexus Mods and collection tabs working
- A game can't be moved or removed while it is being backed up
- Views don't say that there is nothing while they are still being read, or after that failed: a line at the top runs while Conflicts, Saves & Settings, Tools, Explorer, Downloads, Collections, the Nexus Mods tab, Storage and the mod window read, and a failure shows its reason there, with Try Again
- Opening Settings, Keyboard Shortcuts, Storage, a file or another mod's window asks about unsaved text in the mod window first; it was lost
- Notes that couldn't be saved stay in the window, and closing it asks about them, instead of losing them
- Dragging in the mod list: one landing line instead of two, the end of the list included, shown in the High Contrast themes too, and right under the pointer after the wheel scrolled. When the list changes during a drag, the mod on the pointer is the one that moves, never another
- The Collections view stops asking Nexus Mods at the end of the list; when more can't be read it says so, with Try Again
- The Nexus Mods tab doesn't freeze any more when Nexus Mods has nothing to say about a mod's files
- Adding a game: the question about mods outside Stroma waits until the check of the game's files is closed
- An installer's next step starts at its top, with the focus on its first choice
- Sort Files opens with the focus on the files when the game can't use them, not on Install Anyway
- Deleting several mods, downloads or files of Game Output where there is no Recycle Bin asks once for all of them, as VS Code does, not once each; Cancel stops the rest
- Cancel in the uninstaller's question about your data stops the uninstall, with nothing removed yet
- Crimson Desert: the settings made on a profile's first evening with its own saves stay the shared ones (or the profile's, with Own Settings), instead of landing among its saves
- An old version of a mod that couldn't be deleted when it was replaced is listed under its game in Storage's folders (Replaced)
- While a game is moved to a library on another drive it can't be changed, launched or downloaded for, and Stroma says why. It isn't moved or removed while it runs, or while a mod is installed or downloaded for it. What changed meanwhile was lost with the old folder. When that folder can't be deleted at the end, the move counts all the same and a notification says so
- A game moved to another library keeps its tabs, their order and what was open in them, instead of closing them
- The open files of a renamed mod stay open under its new name, with what was typed; they couldn't be saved any more. Those of a deleted mod close, and the question before says which have unsaved changes
- One mistake in drawing a view, a tab or a window no longer takes all of Stroma away ("500 Internal Error" on an empty window): only that place says so, with Try Again and Show Output
- A FOMOD installer that uses one name twice (two groups called "Options") emptied the window, or installed something else than was picked: names used twice are numbered now
- A game in two Steam libraries emptied Stroma's window at the first start and in Add a Game; it is listed once now, where Steam has it
- Adding a keyboard shortcut a command already has emptied the window each time Keyboard Shortcuts was opened; it isn't added twice now, and a file with one twice still shows
- The Output view's filter was wider than its place, which could hide its filter button under the list beside it
- The keyboard goes back to where it was after the command palette, Go to Mod, any list to pick from, the notifications and a menu: the arrows, F2 and Delete did nothing until the next click. With nothing to go back to it goes to the open tab
- A click on a profile's tab puts the keyboard in its mod list, not on the path above it; the same after picking from that path, and after dragging a mod or renaming a tool
- Every view takes the keyboard when it is opened, Downloads its search box; so do a mod's files, the Storage page and the release notes
- A refused API key can be replaced right away: the box keeps the keyboard and says when a key is being checked. Closing it meanwhile no longer signs in
- A tab that opens outside the visible part of the tabs is brought into view
- Closing Stroma asks once about everything that isn't saved. With a mod's window and a file tab open, giving up the first and cancelling at the second lost the window's text without another word
- A collection's page while another game is open: its mods' buttons are off and say why; they did nothing
- A mod list that can't be read says so in its tab, with Try Again; Downloads, the Nexus Mods tab and Tools no longer count or say what they haven't read
- A file's tab shows its mod's new name after a rename
- Renaming or deleting a mod reads every profile first and changes nothing when one can't be read. A single broken Load order.toml made the profiles after it lose the mod's place, its parts and its winners
- A launch that fails on its way no longer leaves the game set to that launch's profile for its next start outside Stroma
- The notes a game update leaves on mods are written before the update counts as seen, so a failure no longer loses them
- Downloads, Collections and the Nexus Mods tab come back where they were left: scrolled as far, the same row active and selected.
- Ctrl+Shift+N, Ctrl+F5 and three other shortcuts did nothing while the cursor was in a search box.
- The mod list, the Explorer, Conflicts, Saves & Settings and Profiles come back where they were left: scrolled as far, folded the same, the same rows active and selected.
- After deleting a mod, a profile, a save or a download the next row is the active one, so Del can be pressed again; the list used to start over at the top.
- Mods moved from the menu are selected and scrolled to; they used to go out of sight.
- Profiles: letters find a profile, Page Up, Page Down and Escape work, and Tab reaches the row's buttons.
- Saves & Settings says when a save folder can't be read; it used to show no saves.
- Settings and Storage: Shift+F10 opens the active row's menu, and a screen reader is told which row is active.
- A right-click on the empty part of a list no longer opens the active row's menu.
- Escape while dragging only ends the drag; the selection stays.
- Nexus Mods and Downloads: another search, filter or order shows its first results; the list used to stay scrolled.
- Clear All Notifications took away running downloads, which then popped up again
- Clicking Install twice installed the mod twice
- What a game or tool wrote to Game Output, or into its output mod, was never told when it ended
- The message about a collection's mods left to download now counts down as they come in
- A menu or the Command Palette stayed open when a shortcut moved the keyboard elsewhere
- A game's Nexus Mods tab, collection or file showed, and launched, the game shown before it
- Remove from Stroma... on Home named a key that did nothing there
- A double click on a tool's Run started it twice
- Keyboard shortcuts work while a search box or another text field has the keyboard; only the keys that edit its text stay with it.
- Hiding the side bar or the panel while the keyboard is in it gives the keyboard to the open tab.
- Launch Again, offered when a game ran without its mods, starts the profile that ran, not the game's main one.
- Launching and closing Stroma wait for saves being deleted or copied in the Saves view, as for the other edits.
- A tool that ends right away with an error and wrote files still tells which files it wrote.
- In a window half a screen wide the Update button lay over the search box and Help over the Back arrow. The box gives way now, and menus that don't fit, as when zoomed in, are under the menu bar's "...".
- Ctrl+Tab right after a start did nothing with a tab open that hadn't been shown yet.
- F3 with the find box closed started at the first match again; it goes on from the last one.
- Switching to another program, or scrolling the row away, while a name was typed applied the half typed name.
- After a menu that opens under a button, and after the title bar's search box, the keyboard is back where it was instead of nowhere.
- With the Recycle Bin turned off, or on a drive without one, Stroma asks before it deletes something for good, as VS Code does. It deleted at once, and said it could be restored.
- A double click on Install no longer installs the next download as well, and Refresh reads the open Downloads and Saves & Settings again.
- The mod list keeps its search when you look at another tab, Ctrl+A no longer selects the text of the whole window, and Tab passes the open tabs in one step.
- A download from a card or a collection says the mod's name instead of "a file"
- Conflicts and Explorer of a game that isn't installed say so, without a Try Again that can't help
- Closing Stroma while something is still being changed stays open when that fails, so that its message can be read
- Revert File says when the file couldn't be read
- An installer or a Crimson Desert mod with elements nested thousands deep is refused instead of closing Stroma
- Enter accepts a list with checkboxes after a click on one of its rows, and Space toggles the row
- Import Backup... works for a game that was removed with its downloads kept: the backup goes in beside them. It said that the game's folder already exists
- Two open files of the same name (two mods' settings.ini) both show: the second one's tab stayed empty
- A file from Windows that isn't an archive, held over the mod list, says that Stroma installs .zip, .7z and .rar archives. It said "From another game"
- A long path in a notification goes on in the next line instead of running out of it
- Go to Mod or File (Ctrl+P) no longer shows the files of the game or profile that was open before, until the search in the new one is done
- Mods can't be deleted while their game runs, as their files can't: Delete in the mod list and Clean Up Unused Mods wait until it is closed. A mod's window had that already
- New File... in a mod's window opens the file just made. The Text Files tab showed the mod's first text file instead
- Choose Nexus Page... says that the list of mods is still being read, how far it is, or that it couldn't be, and finds what is there meanwhile. It said "No matching mods"
- Deleting something larger than the Recycle Bin asks once, in Stroma. Windows' own question came up as well, and after a Yes there the log said that something was deleted for good although it was still there
- A `.ini` packed loose beside a plugin or archive of the same name goes into the game with it
- A tool mod put into the game finds the game beside itself also when it asks Windows for its place in the old way. SKSE's loader does, and said that it couldn't find Skyrim

## [0.50.0] - 2026-12-22

### Added

- Rename Mods to Their Nexus Pages (Mods menu): the mods Stroma named after their files ("Main File", "Triss") listed with their Nexus Mods pages' names, all ticked; Rename gives them the ticked ones. Offered once per game the first time its pages are read. Names you gave are never listed

### Changed

- A mod installed from Nexus Mods is named after its page, not its file: "HD Dryads", not "Naked Light Green Skin". When more files of the same page are installed, each is "Page - File" ("Movie Upscale Project (4K) - 4K Game Movies"), and the mod already there is renamed so as well. The file's new name an update offers (#88) follows the same rule

## [0.49.0] - 2026-12-22

### Added

- The Nexus Mods tab (#87): a game's mods on Nexus Mods as a grid of cards, opened from the Downloads view's globe button, the command palette ("Nexus Mods: Browse", Ctrl+Shift+N) or the game's menus. One source at a time: All Mods, Updates, Tracked, Endorsed, Download History; filters on top that combine (Not Installed or Installed, Has Update, Required by My Mods), an order and a search, all remembered per game. Download History is your own: Nexus Mods tells Stroma when you last downloaded each mod. The game's mods are read once when the tab first opens (about 25 seconds for Cyberpunk 2077) and kept, then read again in the background when a day old, or with Rescan. A card's button fits it: Install (one main file), Browse (its files in the right card), Update or Show in Mod List; Details shows the mod's page in the right card, which then follows the selected card while it is open. Its menu tracks, endorses, opens or copies the page's link, and hides it from the tab. An installed mod Nexus Mods no longer lists shows as removed, as it may be outdated
- Copy Link in every mod page's menu: the mod list's, the Downloads view's and the Nexus Mods tab's
- An update whose file was renamed on Nexus Mods offers the new name: its notification and the mod's right-click menu have "Rename to '<new name>'". Only a mod still named after its old file is asked about; a name you chose stays (#88)

### Changed

- The Downloads view lists the archives in the downloads folder only: tracked mods and updates are in the Nexus Mods tab

## [0.48.1] - 2026-12-22

### Fixed

- The Witcher: Enhanced Edition starts with its mods: Steam's copy of its exe refused Stroma's start ("Application load error 3:0000065432"). A game with a folder DLL now gets its mods through it on every launch: the exe starts as it is, the folder DLL is in its folder for the run, and it goes again afterwards unless mods outside Stroma are on. Folder DLLs come for 32-bit games too, and as dbghelp.dll

## [0.48.0] - 2026-12-22

### Added

- 32-bit games and tools get the mods too: Stroma carries a 32-bit build of its virtual file system and starts a program with the build of its kind (the first step to The Witcher)
- The Witcher: Enhanced Edition: Stroma starts it with mods. A mod's Override and Modules folders go into Data, and loose files go where the game reads them (its resources into Data\Override, DLLs into System); a profile can have its own saves

## [0.47.5] - 2026-12-22

### Fixed

- Stroma's update buttons look for the newest release again before they download or restart: when a newer one came out after the update was found, that one is put in place, instead of the older one followed by a second update

## [0.47.4] - 2026-12-22

### Fixed

- Several downloads at once each have their own notification, named after the mod, instead of one that flickered between them; each one's Cancel stops that download only, and starting a file that is already downloading says so
- A long tooltip (a game Stroma can't start yet) wraps inside its box instead of running past it

## [0.47.3] - 2026-12-22

### Added

- Found in Game Folder (what Check Game Files' Clean Up moved out) in Stroma: Open Folder > Found in Game Folder, the Explorer's locations, Make a Mod from Found Files in the game's menus, and Open Folder and Make a Mod on the card after a clean-up; a mod made of them starts off

### Changed

- The previous run's session log is kept beside the new one (Generated\Session.previous.log), so a start that went wrong can still be looked into after the next

## [0.47.2] - 2026-12-22

### Changed

- New Profile makes an empty profile, every mod off; Duplicate copies one (both copied the current profile)
- A profile tab's menu acts on its profile: Launch '<profile>', Set as Main Profile, Duplicate, Rename and Delete Profile; Remove from Stroma (which removed the whole game) is left to Home and Storage
- The command Launch Game is Launch Profile: it plays the profile shown
- A double-click on a mod's Notes cell types its note right there (the same note as the mod window's Notes tab); a note of several lines still opens the tab

### Fixed

- A mod from Nexus shows the version of the file downloaded, not an older one its author left in the mod's own files

## [0.47.1] - 2026-12-21

### Changed

- A new profile asks whether it becomes the main one, instead of becoming it at once
- The status bar shows the updates only when there are some

### Fixed

- Home kept an old number of updates for a game after its mods were updated

## [0.47.0] - 2026-12-21

### Added

- Set as Main Profile, without launching the game: in the arrow menu of Launch on Home, a profile's right-click menu, the Mods menu and the command palette. The main profile is what Launch on Home and a start outside Stroma (Steam, a shortcut) play

### Changed

- The Profiles list marks the main profile, "Main", instead of the one shown, "Active" (the shown one is the selected row); Open Profile... names it too
- The main profile is only changed by you: deleting it asks which one takes over, and a new profile, which becomes the main one, says so with a button to keep the one before

### Fixed

- Cyberpunk 2077 with ReShade crashed at start when it was launched from Stroma, but not from Steam. Stroma now loads the Steam overlay before the mods' DLLs, as it is when Steam starts the game
- Copying a profile also copied the saves and settings it only keeps aside (turned off), which could take hundreds of MB

## [0.46.0] - 2026-12-21

### Added

- When a tool that sees the mods writes its own load order for the archives (Cyberpunk 2077's `modlist.txt`), Stroma takes it out as the tool closes and, only if it changes which mods win a conflict, says which and asks: Use This Order picks those winners, Cancel discards it

## [0.45.1] - 2026-12-21

### Fixed

- The selected editor tab hid what is written after its name (a mod's file: the mod's name)

## [0.45.0] - 2026-12-21

### Changed

- Mark as Tool... also puts the mod's program in the Tools view (with several programs, you pick the one), and Unmark as Tool takes it out again

### Fixed

- The Tools view could show a tool removed a moment ago again, when the game's list was read again while the change was being saved

## [0.44.1] - 2026-12-21

### Fixed

- The Tools view showed every change to the tools (Add to Tools, a rename, a move) undone until the game was opened again, although it was saved

## [0.44.0] - 2026-12-21

### Changed

- The Explorer opens a mod's text file in an editor tab, as VS Code's Explorer does, instead of the mod's window; Game Output's own files still open in its window, which can make a mod of them

### Fixed

- Lists showed a second, browser scrollbar beside their own once scrolled (the Explorer, the other side bar views): the browser's bar stays hidden
- Opening a JSON file in the editor no longer logs "depends on UNKNOWN service" errors: Monaco's JSON support no longer loads editor features Stroma never chose

## [0.43.1] - 2026-12-21

### Fixed

- A tool built on .NET (such as the Cyberpunk save editor) started with "StromaVFS.dll was not found": its launcher loads DLLs from System32 only, so Stroma now lifts that limit in the tool's memory when it starts it

## [0.43.0] - 2026-12-21

### Changed

- Import Backup refuses a game that is still in Stroma when the backup plays its mods outside Stroma (remove or move it first); otherwise the imported game sets up the folder DLL again for itself, so its mods work outside Stroma at once

### Fixed

- Back Up... starts in your real Documents folder, also when Windows moved it (OneDrive, another drive)

## [0.42.0] - 2026-12-20

### Added

- A collection page's mods have a right-click menu: Show in Mod List once installed (else what its button does), Open
  Mod Page and Copy Link.
- A mod page's files and requirements (in the side bar and the mod window's Nexus Mods tab) have their buttons in a
  right-click menu too.
- A tool that writes into a mod has "Show Output Mod in Mod List" in its menu.

## [0.41.0] - 2026-12-20

### Added

- "Go to Mod..." (Ctrl+P or Ctrl+E, VS Code's Go to File keys; View menu): the open profile's mods by name, each with
  its separator, the one picked shown in the mod list.

### Changed

- A page's tabs (the mod window's, a mod page's, a collection's) and the Nexus Mods tab's buttons are one Tab stop,
  as VS Code's extension editor tabs: Left and Right move between them (Home and End to the ends), Enter or Space
  opens one (#72).

### Fixed

- 0.40.0's fix for a second Stroma taking over the installed one's folder DLL note missed Stroma's start, which put
  the folder DLL back as Mods Outside Stroma wants it and wrote the note again: that start leaves it now too.

## [0.40.0] - 2026-12-20

### Added

- Signing in with Nexus Mods in the browser shows "Signing in to Nexus Mods..." in a notification with a Cancel that
  ends the wait, as VS Code's sign-ins do (it could only time out after 10 minutes). Cancelling says nothing more.
- The Explorer and the Conflicts view lead to each other: a file of a mod that shares files with others has Show
  Conflicts in its menu, and a Conflicts file has Reveal in Explorer View (VS Code's), which unfolds the Explorer
  down to it.
- "View: Show Mods", "View: Show Downloads", "View: Show Conflicts" (Ctrl+Shift+F, the key of VS Code's Search view)
  and "View: Show Saves & Settings", in the command palette and the View menu: every side bar view has its command
  now, each bindable to a key.

### Fixed

- The Explorer's listing refuses a folder path that leads out of the game's folder (the interface never asks for one;
  checked in the core all the same, as every other path from the interface is).

## [0.39.0] - 2026-12-20

### Changed

- The Explorer shows the open game's folder as the game sees it, the mods merged in: each file's winning mod at its
  end (and how many it wins over), the game's own files dimmed, folders read as they open. Right-click a mod's file to
  show its mod in the list or hide the file in that mod; Reveal and Copy Path take the real file. The libraries and
  each game's folders it listed before are in each game's menus as Open Folder (its tab, its Home card, the Storage
  page) and in the breadcrumb's game picker.
- Open User Settings (TOML), Open Keyboard Shortcuts (TOML) and the new Open Game Settings (TOML) (the palette, a
  game's tab menu) open the file in Stroma's own editor tab instead of another app, as VS Code opens its settings
  files: saving applies it at once, a tab with unsaved changes shows a dot and asks before it closes, and a Game.toml
  that wouldn't read isn't saved (the game would be lost to Stroma).
- A text file in the Explorer opens on Enter or a double click: a mod's in that mod's Text Files tab, at the file; the
  game's own in a tab where it can only be read.

## [0.38.0] - 2026-12-20

### Added

- The Saves & Settings view (the save icon on the activity bar): the open profile's saves and settings files, its own
  or the shared ones, newest first with their dates and sizes (Steam Cloud's own file left out). Right-click a file to
  show it in File Explorer, copy a save to another profile or into the shared saves, or delete it (to the Recycle
  Bin); right-click a group for the profile's Own Saves / Own Settings switches. Delete and Shift+Alt+R work on the
  focused file.
- Turning Own Saves or Own Settings off can also delete the profile's own ones (to the Recycle Bin, once confirmed),
  besides keeping them aside or moving them into the shared ones.

### Changed

- The Mods view has only its Profiles section: the empty Output and Saves placeholders are gone (Game Output is the
  mod list's row, saves have their own view).

### Fixed

- A game moved to another library plays its mods when started outside Stroma right after the move: the default
  profile's mods are made ready again at once, not at its next change.
- Copy Saves To offers only profiles where the copy changes something: between two profiles that both play the shared
  saves it would have copied them onto themselves (the core refuses that too).
- Deleting a profile with its own saves or settings says they go with it.
- Turning Own Saves or Own Settings off again with a set already kept aside sends the older set to the Recycle Bin
  instead of deleting it outright.

## [0.37.0] - 2026-12-20

### Added

- Own Saves and Own Settings, per profile, for Cyberpunk 2077 and Crimson Desert: right-click a profile (or the Profiles
  view's "...") to give it saves and settings of its own, started empty, as a copy of the current ones, or with the ones
  it kept. While the game runs from Stroma, or a start outside Stroma plays the default profile, the game reads and
  writes the profile's own; the game's real folders, and so Steam Cloud, keep the shared ones. Turning it off keeps
  them aside or moves them into the shared ones. Open Saves Folder, Open Settings Folder and Copy Saves To are in the
  same menus, and the profile list shows an icon for each.

### Changed

- The plug on a game's picture on Home switches Mods Outside Stroma: bright when on, faded when off.
- Turning Mods Outside Stroma on asks first, with a warning that online modes can ban modded games (turn it off or use
  Play Vanilla before playing online); "Don't ask again" ends that, and Settings' Dismissed Notices brings it back.
  Adding a game asks in the same card, in place of a Windows dialog.
- The status bar no longer counts conflicts: the mod list's flags and the Conflicts view show them.

## [0.36.1] - 2026-12-20

### Changed

- Home shows a game's states on its picture's top right corner: a plug for Mods Outside Stroma, Not installed, Can't
  be launched yet. The plug is the status bar item's and the palette command's icon too.
- The search box in the title bar names the active tab's game and profile (`Cyberpunk 2077 · Default`), or the tab
  itself where it has no game (`Home`).

## [0.36.0] - 2026-12-20

### Added

- The Storage page's two halves can be resized: drag the line between the libraries and the library's details (200 to
  350 px), as in VS Code's Profiles editor. Once dragged, the list keeps its share of the width as the window resizes.
- Mods Outside Stroma, a switch per game: whether starting the game from its store or a shortcut plays its mods. Stroma
  asks when a game is added (games added before, at the next start); turned on, it works at once, without a launch
  from Stroma first. A badge on Home and an item in the status bar show it; each menu of the game (and the command
  palette) switches it.

### Changed

- Play Vanilla takes Stroma's DLL out of the game's folder for the run, and puts it back when the game has closed.

## [0.35.4] - 2026-12-20

### Added

- Cyberpunk 2077 plays its mods when it's started outside Stroma (from Steam, REDlauncher or a shortcut), as Crimson
  Desert does: after its next launch from Stroma, a small DLL of Stroma's sits in `bin\x64` as `powrprof.dll`. A game
  file can name its own with `folder-dll`.

### Fixed

- Alt+Tab shows Stroma's icon, not Windows' blank program icon. The window's class carries the app's icon now, as VS
  Code's does; the taskbar still draws it from the app's icon file.

## [0.35.3] - 2026-12-20

### Security

- A Mod Manager Download link (`nxm://`) is taken only when its game and collection names are plain names, as Nexus
  Mods' are: a crafted link could otherwise steer which Nexus Mods address Stroma asked with your sign-in.

## [0.35.2] - 2026-12-20

### Security

- Every link opens through Stroma's own check, which opens web addresses only: the interface no longer has the
  opener plugin's permission or its script that opened any `target="_blank"` link (the release notes' links used it).

## [0.35.1] - 2026-12-20

### Fixed

- Ctrl+Shift+P and F1 open the Command Palette while a search box has the focus too, as in VS Code (they did
  nothing there, for example right after View: Show Collections).

### Security

- A downloaded update's signature is checked again right before it takes Stroma's place, not only when it was
  downloaded (it can wait in your folder for hours).
- Add to Tools on a mod's program checks that the program is inside the mod, as every other action on a mod's files
  does.

## [0.35.0] - 2026-12-20

### Security

- Stroma's window runs with a content security policy: it loads only its own scripts and talks only to its own core,
  so even a page text that slipped through as code could not run.

## [0.34.0] - 2026-12-19

### Fixed

- A mod's name on a collection's page did nothing when the collection was for the open game. It now opens the mod's
  window on its Nexus Mods tab when the mod is installed, and its page in the browser when it isn't.

### Security

- Stroma sends your Nexus Mods sign-in only to Nexus Mods' own servers, whatever link a request was built from.
- A mod's file path from the window is checked to stay inside the mod before Reveal in File Explorer, as for every
  other file action; 7-Zip never reads an archive's name as a switch.

## [0.33.0] - 2026-12-19

### Added

- Collections install as their curators set them up (#64): each optional mod is asked about in turn, mods with an
  installer get the collection's choices (the installer only asks when they no longer fit), and the mod list is put
  in the collection's order. A signed-in account reads these from the collection's revision.
- Download with Mod Manager on a collection's page on Nexus Mods opens the collection in Stroma (#64), in its game's
  profile, ready to install.
- Collection updates (#64): Stroma remembers which collection and revision each profile was installed from (the
  profile's `Collections.toml`), and the Collections view lists them in an Installed section with Update when a newer
  revision is out. Its page then marks what the new revision adds, changes and removes before Update to Revision N
  applies it: removed mods and replaced files are turned off, new and changed ones installed as Install does.
- Clean Up Unused Mods... (Mods menu, the command palette, the mod list's and the Mods view's menus): the mods no
  profile has on, each with a Keep box, unticked; what isn't kept goes to the Recycle Bin after a question. After a
  collection's update it shows by itself when that update left mods unused, those marked as outdated and listed first.

## [0.32.0] - 2026-12-19

### Added

- A Collections view (#64, Ctrl+Shift+X): the game's Nexus Mods collections, most endorsed first, with a search. A
  collection opens in the editor with its mods and its description. Install puts its mods into a new profile named
  after it, or the one in use: those installed already are turned on, downloaded ones installed, and the rest
  downloaded (Premium) or listed with a Download button each (free accounts). Each mod's row says where it stands.
  Optional mods and the collection's own choices and rules come next.

## [0.31.0] - 2026-12-19

### Added

- Several games backed up at once (#43): Back Up... on the Storage page takes every game picked, and Back Up All
  Games... (a library's menu, the Command Palette) takes a library's games, or all of them. The folder is asked once;
  each game gets its own .zip there, and an existing backup is never replaced.
- Make Default for This Drive, in a library's menu (#43): Add Game puts the games installed on that drive into this
  library instead of the drive's StromaLibrary. One library per drive.
- A warning for games whose anti-cheat may ban for mods (#59): Easy Anti-Cheat, BattlEye and others found in a game's
  folder, and multiplayer games known to ban (Counter-Strike 2, Call of Duty...). Add Game names the anti-cheat beside
  such a game and asks before adding it; a game added earlier is asked about at its next launch with mods. Once the
  risk is accepted, Stroma doesn't ask again for that game. The list is a readable file (data\anti-cheat.toml).

## [0.30.0] - 2026-12-19

### Changed

- A tool mod whose files go into the game now runs from its place in the game (#56): it finds what other mods put
  beside it, and its own files where it expects them. Before, it ran from its mod's folder.

### Security

- Dependencies with published advisories updated: serde_json, url and cookie (Rust), and DOMPurify (inside the text
  editor).

## [0.29.0] - 2026-12-19

### Added

- A tool that sees the mods locks Stroma while it runs, as the game does (#56): the card names the tool, the game
  can't start under it, and Stroma follows the tool until it has closed. What it wrote then shows in Game Output, as
  after a game.
- A tool's menu has Choose Output Mod... (#56): what a tool that sees the mods writes can go into one of the mods
  instead of Game Output.

### Fixed

- A file a program made by a name relative to its start folder in the game's folder (as a command prompt's
  `echo x> file` does) was written into the real game folder instead of Game Output.
- Renaming a mod keeps the tools in it, or writing into it, working: their programs and folders follow the new name.

### Changed

- Stroma is open source under the Mozilla Public License 2.0 (#13). THIRD_PARTY_NOTICES.md lists every package built
  into it with its licence, and every release checks that the list is current.

## [0.28.0] - 2026-12-19

### Added

- The Conflicts view names the files inside Cyberpunk 2077's archives that it could only count before ("102 files"),
  for archives made without a list of their paths. Stroma fetches the game's own list of paths once, the first time
  the view needs it (30 MB, from red4lib; the status bar shows it), and keeps it in its Tools folder. Files added to
  the game after its 2.1 update aren't in that list and are still counted.

## [0.27.0] - 2026-12-19

### Added

- Mark as Tool... in a mod's right-click menu: for a mod that is a program you run, such as a save editor, rather than
  files for the game. It asks where its files go: into the game's folder as any mod's (for a tool that must sit beside
  the game), or nowhere, so it runs from its own folder and the game gets none of its files. A tool is never marked as
  a mod the game gets nothing from, and launches don't leave it out for that. The mod list says "Tool" after its name;
  Change Tool Files... and Unmark as Tool are in the same menu, and an update keeps the choice.
- A program among a mod's files has Run and Add to Tools in its right-click menu in the mod's window. It runs seeing the
  mods, as a tool does; a tool whose files go into the game starts in its place in the game's folder.

## [0.26.0] - 2026-12-19

### Added

- A Tools view (Ctrl+Shift+D, as VS Code's Run and Debug): a game's own programs next to it, such as save editors,
  mod tools and configurators, each added with the view's +. The game is always first. A tool sees the game's
  folder with the mods, as the game does, and what it writes goes to Game Output; turn off Sees the Mods to run it as
  it is. The title's green ▷ runs the one chosen in its dropdown. Its right-click menu edits the arguments and the
  start folder, reorders, renames and removes. Tools are kept per game in the library's `Tools.toml`.
- The editor title's Launch button has a dropdown, as VS Code's Run button: it runs the game or the tool chosen there.
- A Run menu in the menu bar: Run Chosen Tool, Launch Game, Play Vanilla, Select and Run... and Add Tool....

### Fixed

- A program the game starts (a launcher, a crash reporter, a tool) saw the game's own files instead of the mods' when
  it was started by its short 8.3 name (`C:\Users\RUNNER~1\...`): the VFS took it for a program outside the game's
  folder.

## [0.25.9] - 2026-12-19

### Fixed

- Scrolling the Downloads view stopped showing new mods: the rows stood still however far it scrolled. A section
  scrolled past grew by as much as the view scrolled, pushing the rest down with it.

## [0.25.8] - 2026-12-19

### Fixed

- The Downloads view still stuttered while it read the Nexus pages: each batch of pages that came rebuilt the
  Tracked section by searching every download and mod for each tracked mod, about a tenth of a second each time. They
  are looked up directly now, and the side bar sorts the rows with one shared comparison.
- The log filled with "ResizeObserver loop completed with undelivered notifications" while the Downloads list
  resized.
- Each new line in the Output view wrote every earlier line's date out again; each line is written out once.

## [0.25.7] - 2026-12-19

### Fixed

- Stroma lagged while the Downloads view read its Nexus pages, more so the longer the list: every row was in the
  page and every waiting row's shimmer ran, in view or not. The list now keeps only the rows in view in the page, as
  the mod list does, only those rows shimmer, and the pages are read 50 at a time so the first ones show sooner.

## [0.25.6] - 2026-12-19

### Fixed

- Stroma got slower the more downloads the Downloads view listed: the loading shimmer under every mod picture kept
  running after the picture had loaded, hidden but drawn every frame. It stops once the picture is there.

## [0.25.5] - 2026-12-19

### Fixed

- Restart to Update said each game "is open in another Stroma on this PC": the new Stroma opened the games while the
  old one still held them. The old one now lets go of them before the new one starts, and a Stroma that took over
  from an older one reads its games again once that one has quit.
- The Downloads view froze for about half a second when the Nexus pages arrived: each row's text faded in through a
  script that read every element's style first. It is a plain CSS fade now, and the skeletons' shimmer moves without
  repainting.

## [0.25.4] - 2026-12-19

### Changed

- While the Downloads view reads the Nexus pages, a row still waiting for its page shows shimmering bars where its
  picture, name, summary and author go; the text fades in over them when the page arrives, and the picture once it
  has loaded. When Windows asks for less motion the bars stay still.

## [0.25.3] - 2026-12-19

### Fixed

- Cyber Engine Tweaks mods with a log or settings file in Game Output failed to load ("sol: file error: cannot
  open"): Windows named a mod's file by where it really is, so CET found its init.lua outside its own folder. Files and
  folders the game gets from mods and Game Output are now named by their place in the game's folder.
- A mod's picture in the Downloads list and on the mod pages no longer flickers in: the placeholder stays until the
  picture has loaded, and the picture fades in over it.

### Changed

- The update check runs 3 seconds after start-up instead of 30.

## [0.25.2] - 2026-12-19

### Changed

- A requirement the mod ships whole itself (it has every file of the installed one at the same place) no longer warns
  when that one is switched off; the mod page says Included in this mod.

## [0.25.1] - 2026-12-19

### Changed

- A requirement its author's note calls optional ("Optional", "Recommended", "not required", "only if you want...")
  no longer warns when it is switched off; the mod page marks it Optional.

## [0.25.0] - 2026-12-19

### Added

- A mod whose every file other mods override, loose files and those packed in its archives alike, is dimmed in the
  mod list: the game gets nothing from it. Its conflicts arrow says so, and the filter Fully Overridden finds them. An
  archive counts only when every file in it loses to another version.

## [0.24.1] - 2026-12-19

### Changed

- Requirements warn only when a required mod is installed but switched off in the profile. Nexus pages list
  alternatives (one of several body mods) and related mods as required too, so one that isn't installed is only listed
  on the mod page, with Get. The filter is now Requirements Switched Off.

## [0.24.0] - 2026-12-19

### Added

- Missing requirements: a mod whose Nexus page lists another mod as required, when that mod isn't installed or is
  switched off in the profile, gets the mod list's yellow warning flag, saying what it needs. Its right-click menu
  offers Switch On or Get for each, and Ignore Requirements for those the author only meant as optional. The mod page
  lists all of its requirements, DLCs and requirements outside Nexus Mods too. The filter Missing Requirements finds
  them. Requirements come with the Nexus pages Stroma already reads, so no extra requests.
- Move To in the mod list's right-click menu: Top, Bottom, or right after a mod or separator picked from a list (the
  quick pick filters as you type). It replaces Move to Separator....

### Changed

- The mod list's Collapse All and Expand All buttons are one button, as in VS Code's Search view: Collapse All while a
  separator is open, Expand All once all are collapsed.

## [0.23.0] - 2026-12-19

### Added

- Downloads: Reset Downloads Folder, in the Downloads view's "..." menu and the command palette, goes back to the
  game's own `Downloads\` folder after another one was chosen.

### Fixed

- A mod updated from a Nexus page whose author uploaded the same file twice (same name and version) kept showing as
  needing an update. Downloads now leave a `.meta` note beside the archive naming the exact Nexus file, so the
  install records the file it really came from.

## [0.22.1] - 2026-12-19

### Fixed

- Mods installed without their exact Nexus file known (from an imported mod list, or an archive without notes) were
  never checked for updates, without a word. Their archive is now looked up on Nexus by its MD5 when updates are
  checked, once, and the file found is kept in the mod's `Mod.toml`. A mod whose archive is gone still can't be checked.

## [0.22.0] - 2026-12-19

### Added

- A download from Nexus Mods that breaks off goes on from where it stopped instead of starting over, by itself while
  the connection keeps bringing more, and the next time you download the file if it gave up (or Stroma was closed).
- A finished download is checked against Nexus's record of the file: its size, and its MD5. One that doesn't match
  downloads once more from the start.

### Changed

- Home works like a browser's new tab page: New Tab (Ctrl+N, the + beside the tabs) always opens Home in a new tab, so
  several tabs can show it, and the + no longer disappears. Picking a game turns that tab into the game. View > Home
  goes to a Home tab that is already open.

### Fixed

- Downloads from Nexus Mods that took longer than 30 seconds failed with "error decoding response body", whatever the
  connection: the time limit meant for Nexus's quick answers covered the whole download. A download now only stops
  when the server goes silent for 30 seconds.

## [0.21.0] - 2026-12-19

### Added

- Collapse All and Expand All for the mod list's separators: buttons beside Launch, and in the list's and a separator's
  right-click menus.

### Fixed

- Dragging a separator moved only its title, so the mods under it ended up under the separator above, and the dragged
  separator took over the mods where it landed. A separator now moves with its mods, and only lands above another
  separator or at the end.
- A change to the layout (such as folding a separator) in the last half second before closing Stroma was forgotten.

## [0.20.1] - 2026-12-19

### Added

- Dragging mods near the top or bottom of the mod list scrolls it, as in VS Code.

### Fixed

- Separators flickered while a mod was dragged over them.

## [0.20.0] - 2026-12-19

### Added

- **FOMOD installers**: a mod whose archive asks questions when it is installed (texture sizes, patches for other mods,
  ...) asks them in Stroma, one step at a time with Back and Next, each option's picture beside it. Steps and options
  follow the installer's rules, such as a step that only shows after a certain choice, or a patch that is recommended
  when the mod it patches is installed.
- Change Options... in the right-click menu of such a mod asks again, starting from the answers you gave.
- An update of such a mod installs with your earlier answers when it asks the same questions, and asks again otherwise.

## [0.19.1] - 2026-12-17

### Fixed

- Many conflicts inside Cyberpunk 2077's archives were missing: different files were taken for identical copies, as the
  checksums the archives give are often wrong. Stroma now compares the files themselves.

## [0.19.0] - 2026-12-17

### Added

- **Conflicts inside Cyberpunk 2077's archives**: the Conflicts view and the mod list show the mods whose archives change
  the same file of the game, and which of them the game uses. Identical copies are no conflict. Files an archive doesn't
  name are shown as a number.
- Let This Mod Win, in the right-click menu of a mod that loses such files: the game then uses its version. Use the Game's
  Order takes it back. Without it, nothing changes: the game loads archives by name, or as a mod's `modlist.txt` says.

### Fixed

- Update installs the new version in the mod's place whatever the download is called. One with another name than the
  mod's was installed as a second mod, and the old one stayed under Updates.

## [0.18.0] - 2026-12-17

### Added

- A click on a mod's update flag in the mod list updates it, as does Update to... in its right-click menu.

### Fixed

- The Flags column of the mod list stays as wide as its icons.

## [0.17.0] - 2026-12-17

### Added

- Check for Updates... in the Help menu and the command palette, besides the Manage gear's menu.
- The message after tracking your installed mods opens up: click it, and it lists the mods, each a link to its row in the
  mod list.

### Changed

- The notice in the corner of the screen while a game starts with its mods looks like VS Code's notifications: one line,
  with the progress along its bottom edge.

### Fixed

- The title bar shows an update from the moment it is found, its download too. On a slow connection, an update was found
  and nothing showed for minutes.
- An update's download is no longer given up after ten minutes: it takes as long as the connection needs. If it fails,
  the Update button stays, to try again.

## [0.16.0] - 2026-12-17

### Added

- Conflicts show in the mod list itself: select a mod, and the mods that win over it are tinted green, those that lose
  to it red, with marks beside the scrollbar and counts on folded separators. Several selected mods work too, and so does
  Game Output.

### Changed

- The conflicts flag tells what it is: an arrow up for a mod that wins files, down for one that loses them, both ways for
  both.
- The mod list's column titles have the list's own background, not a lighter one.
- The arrow of a separator, or of a mod with parts, only folds it; the selection stays.

## [0.15.0] - 2026-12-17

### Added

- **Cyberpunk 2077**: Stroma starts it with its mods, and nothing is put into the game's folder. Cyber Engine Tweaks,
  RED4ext, redscript, TweakXL and ArchiveXL are installed like any other mod, without a separate tool for files that
  belong beside the game's exe. The game is started by Stroma itself, past its launcher; started from Steam it runs
  without mods. After a game update, the script caches kept in Game Output are made anew. REDmods aren't deployed yet.
- A game Stroma can't launch with mods yet says so on its Home card, and everywhere Launch is greyed out its hover gives
  the reason.
- Every mod installed from Nexus Mods is in the Downloads view and checked for updates, also when its archive was deleted.
- A click on the updates in the status bar opens them.

### Fixed

- An add-on on a mod's page is no longer offered the page's main file as its update, which would have replaced it.
- The status bar shows how many updates there are; it always said 0.
- Of several mods from one page, the one with an update is checked, not only the first.

## [0.14.1] - 2026-12-17

### Fixed

- Mods that replace a DLL the game loads by itself, such as ReShade's `dxgi.dll`, now load when the game is started with
  its mods. ReShade's settings and log are kept in Game Output. If you already have ReShade as a mod and it is greyed out,
  choose **Fix Files...** in its menu and use its `root` folder as the game folder.

## [0.14.0] - 2026-12-17

### Added

- When Stroma can't tell how to install a mod, a window shows everything in its archive so you can sort it out. Pick the
  folder that belongs in the game's folder, untick what you don't want, drag files where they should go, and unpack
  archives inside it. A line below the files tells you right away what the game would get.
  - Stroma remembers it for the mod, so an update with the same folders is sorted the same way without asking.
  - Open it any time with **Fix Files...** in an installed mod's menu, or **Choose Files...** in a download's.
- A mod the game can't use anything from is greyed out in the mod list with a warning, which says what is wrong. The
  **Needs Fixing** filter shows only these mods.

### Changed

- Launching leaves out mods the game can't use and tells you which, where a mod with unreadable files used to stop the
  launch.
- A mod in an archive inside its archive is found and installed by itself.
- The New Tab button is a tab like the others in its place and highlight, and is gone while Home is open in any tab.

## [0.13.0] - 2026-12-17

### Added

- A mod's window has a **Text Files** tab: read and edit the mod's settings and other text files in VS Code's own editor,
  with colours, folding and find and replace. While you search, the list shows how often each file has the words.
  Double-click a text file under Files to open it there. Ctrl+S saves, and closing with unsaved changes asks first.
  - When the game has its own changed copy of a file, that one opens, as it is the one the game uses.
  - Updating a mod keeps the files you edited. When the new version changed one of them too, Stroma asks which to keep.
- A mod's window has a **Nexus Mods** tab: the mod's whole description with its pictures, its changelog and its files, to
  install or update from there. Links to other mods of the game open in the same place, with a button to go back. It works
  without signing in.

### Fixed

- Escape closes a window like the Settings also when the button or link you last used is gone.

## [0.12.0] - 2026-12-16

### Added

- Double-click a mod (or press Enter on it) to open its window, with its picture and details from Nexus Mods, buttons to
  disable, reinstall, update or uninstall it, and these tabs:
  - **Files:** everything in the mod. The eye on a file or folder hides it from the game without deleting it, in every
    profile. Updating the mod hides the same files again, and tells you when one is no longer there.
  - **Conflicts:** which files it shares with other mods, and who wins.
  - **Notes:** whatever you want to remember about the mod. Notes are saved while you type, and links in them open with
    Ctrl+click.
- The mod list has a Notes column: it shows the first line, and all of it when you hover over it. Sort by it to bring mods
  with notes to the top, or filter by "Has Notes".
- Game Output, the files your game and its mods wrote while playing, is now the last row of the mod list while there are
  any. It shows when they replace a mod's files. Open it to see them all; turn them into a mod, move them into one or delete
  them, all at once or file by file.

### Changed

- The message after playing has a button to see the files that were written.

## [0.11.0] - 2026-12-16

### Added

- The mod list is a table with columns: On, Name, Flags, Version and Priority, and if you like Nexus ID, Author,
  Installed and Size. Right-click a column title to choose them, drag titles to reorder them, drag the lines between them
  to resize them. View > Mod List Columns has the same list.
- Click a column title to sort by it, and again to turn the sorting around. Separators always stay where they are: the
  mods under each one are sorted. Priority is the order the game gets, and where the list starts.
- Flags show at a glance which mods have an update on Nexus Mods, need a check after a game update, share files with
  other mods, and are tracked or endorsed. Hover over one to see what it means. A folded separator sums up its updates and
  checks.
- Filter the mod list from the find box (Ctrl+F, then the funnel, or Filter Mods... in the menus): updates, conflicts,
  enabled, tracked, endorsed and more, several at once. "Tracked, Not Installed" lists the mods you track on Nexus Mods and
  don't have yet, each with a button to get it.

### Changed

- The separator of the mods you are looking at stays at the top while you scroll, and says how many of its mods are on.
- Each profile remembers which separators you folded.
- While the list is sorted by something other than priority, a mod can only be dropped on a separator, which puts it at
  the end of that group.
- Updates on Nexus Mods are looked up when a game opens, not only when Downloads does.

## [0.10.3] - 2026-12-16

### Changed

- The New Tab button is gone while Home is showing, where it had nothing to open.
- A mod's page in the side bar lists the mod's other files on Nexus Mods under the ones you have downloaded, each with
  its own Install (or Download) button.

## [0.10.2] - 2026-12-15

### Fixed

- Nexus Mods features (tracked mods, endorsements, mod pages, updates, Mod Manager Download) work for every game Nexus
  Mods has, not only Crimson Desert: Stroma looks the game up there by its name, once, and keeps the answer in the
  game's `Game.toml`, where you can correct it.

## [0.10.1] - 2026-12-15

### Changed

- Dragging a game on Home takes a small copy of it along with the pointer, and the place it came from and the place it
  lands in stand out more.
- The button for a new tab looks like the tabs beside it, with a label. When the tabs need the room it shrinks to a +.

## [0.10.0] - 2026-12-15

### Added

- **Home**: all the games Stroma manages on one page, with their pictures from Steam, how many mods are on and when you
  last played. It opens with a new tab and shows whenever no tab is open. Picking a game turns the Home tab into that
  game, or goes to its tab when it is open already.
- Home's **View** button shows the games as banners, covers or a list, ordered by last played, by name or your own way:
  drag a game where you want it (or Alt+Up / Alt+Down). Ctrl+wheel goes through the views.
- On Home you can launch a game straight away, switch the profile it is played with, and see and open what needs
  attention: mod updates, and mods to check after a game update. The arrow beside Launch has Play Vanilla and launching
  another profile; a right-click has everything else.
- A **+** after the tabs opens a new one.

### Changed

- New Tab (Ctrl+N) opens Home. The list of every game's profiles it used to open is File > Open Profile...
- Home takes the place of the Welcome page and of the empty editor's shortcuts.

## [0.9.2] - 2026-12-15

### Fixed

- Removing a game, mod or profile whose folder holds a file named like a Windows device (a stray `nul`) works. It used to
  stop with "couldn't move to the Recycle Bin" and leave that file behind.
- The game file check no longer calls a game's own empty files changed (two in Cyberpunk 2077's REDmod), which Clean Up
  then moved out and had Steam restore, every time.

## [0.9.1] - 2026-12-15

### Fixed

- Crimson Desert mods that put a plugin (ASI) and a mod folder with its own game files side by side in one archive
  install whole: the folder's game files go to their places in the game instead of next to the plugin.
- Mods that name a character's looks and skeleton the way older DMM versions do are applied (`lookup_22`, `lookup_25`).

## [0.9.0] - 2026-12-15

### Added

- The bar that shows how far the mods are also says what is being done ("Merging ui\menu.xml"), in the launch's card and
  in the pill. Once the game starts, both go on with the mods being mounted in it: its packed files, then each plugin by
  name. Then they say what is loaded, and what isn't: a plugin Windows refused, or files a game update keeps out.
- Crimson Desert mods that change the game's data (DMM's JSON of format 3) now work: items, shops, characters,
  inventories, knowledge and the other tables, the DLC's included, the game's texts and its part prefabs. Several mods
  can change the same table, and when two add the same new item, the first one's stays. Stroma reads
  how the tables are laid out from the game itself, so it shouldn't need a new version for every game update.
- A change that can't be made is left out and said at the launch, with the mod, the file and the reason.
- Mods' JSON files may have comments and a comma after the last of a list, as in DMM.

### Fixed

- Moving changed files out of a game's folder (and moving a game to another drive) stopped with "The parameter is
  incorrect" at a file with a name Windows keeps for devices, such as `nul`. Such files are moved like any other.

## [0.8.0] - 2026-12-15

### Added

- After a game update, Stroma asks before the game starts with its mods, and says which version it went from and to:
  play, play without mods, or not now. Launched from Stroma, its card asks and lists the mods with plugins (ASI, DLL),
  the likeliest to need an update of their own. Started from Steam or a shortcut, the game waits while the pill in the
  corner of the screen asks.
- A progress bar while the mods are prepared: in the card at a launch, and in the pill when a start outside Stroma has
  to prepare them for a new version of the game (until now such a start ran without its mods).

## [0.7.0] - 2026-12-15

### Added

- Crimson Desert mods that change the game's files instead of replacing them now work: DMM's `.merge` and `.patch` files
  (XML and CSS), its `name__tag.xml` merges and its JSON byte patches. Several mods can change the same file: their
  changes come together in the order of the mod list, and so do several mods' own copies of one XML file.
- Mods made for older game versions find their files again when the game renamed them (with or without `cd_` in front)
  or the mod names them by a short path, as in DMM.
- A change that doesn't fit the game's file is left out and said when the game starts; Output lists each one.

### Changed

- The Conflicts view leaves out files that are merged, and readmes: there every mod's changes reach the game.
- Only table edits (JSON mods of format 3) and prebuilt packs still keep the game from starting.
- Getting a long mod list ready no longer holds up the window; a launch shows it in the status bar.

## [0.6.0] - 2026-12-15

### Added

- Tracked mods work like downloads: a click opens the mod's page on the right with its files and changelog, even when you
  never downloaded it, and its row has Install, Update and the gear with the full menu. Install downloads the mod's main
  file and installs it (with Nexus Mods Premium), asking which when there are several; without Premium, Download opens its
  files on Nexus Mods.
- A download's menu has Show in Mod List when it is installed.
- A second click on the name of the mod already selected renames it, as in File Explorer (after Windows' double-click
  time).

### Changed

- Profiles are renamed right in the side bar, like mods, and a new or duplicated profile's name is typed there too.
- The right side bar and the panel close by themselves once they have nothing to show, also when Stroma starts. Opened
  by hand they stay, so a view can be dragged in.

### Fixed

- Installed mods got the archive's whole file name ("WaypointRoute 1.2.10 3931 1.2.10 2026-11-13T14-11Z ..."). They are
  now named after the mod ("Waypoint Route"), without the version and what Nexus Mods adds to a download. Installing
  another version of a mod asks whether to replace it, whatever it is called by now.
- Downloads and the mod's page on the right kept showing a deleted or renamed mod as installed, with Reinstall, until
  they were refreshed. They now follow every change to the mod list.
- A mod's page on the right didn't scroll.
- The gear's menu on a mod's page caused an error ("effect_update_depth_exceeded") in the log, from 0.4.1 on, as could
  any menu that opened between two pixels.
- A new profile was missing from the Profiles list after going back to another profile's tab. A tab now shows what changed
  in the game's other tabs, such as a newly installed mod.

## [0.5.0] - 2026-12-15

### Added

- Crimson Desert runs with mods that change its packed data: replaced and new textures, models, interface files and the
  like now reach the game (game version 2.07). Nothing in the game's folder changes. Merges, patches and table edits
  (`.merge`, `.patch` and JSON mods) come next; a launch with one of those enabled names it and doesn't start.
- When a game update changed how the game looks up its files, the game runs without those mods instead of with broken ones,
  and Stroma says so when it ends.

### Fixed

- A launch with mods that change packed data started as if all was well, though the game never got their files.

## [0.4.1] - 2026-12-15

### Fixed

- A menu's text jumped up a pixel as it finished opening, where its button lies between two pixels (the Storage page's
  Add Game... arrow).

## [0.4.0] - 2026-12-15

### Added

- The Explorer view, first on the activity bar (Ctrl+Shift+E): every library with its games, each game's folders
  (Game Folder, Mods, Profiles, Downloads, Game Output, Generated) and Stroma's own. A click opens a profile; a double
  click or Enter opens the mod list, the downloads, the log, or the folder in File Explorer. The right-click menus
  reveal a folder, open it in a terminal and copy its path, and have a game's and a library's actions. A game's sizes
  show on hover, and a folder that isn't there is marked.
- The breadcrumbs above the mod list open pickers, as VS Code's: the game's lists its folders, the profile's lists the
  game's profiles.

## [0.3.10] - 2026-12-15

### Fixed

- The notice stayed a pill until the game had covered it, so for as long as the game loaded. It turns into the badge
  after five seconds.

## [0.3.9] - 2026-12-15

### Changed

- The notice for a game started outside Stroma is smaller and in the screen's bottom right corner: a pill naming the
  game and its profile, then, once the game has covered it, a badge with only Stroma's icon. The pointer opens either
  into one line with its buttons.

### Fixed

- The notice stayed on top of Crimson Desert for a few seconds once that filled the screen. It hides while any window
  of the game's reaches its place, also with another program in front.

## [0.3.8] - 2026-12-15

### Added

- While a game runs, a card locks the window, as MO2 does: it says which profile the game plays, and Unlock opens the
  window for that run. It shows however the game was started, and again when Stroma starts while a game runs. "Don't
  Lock Again" (the Games: Lock While Running setting) turns it off.
- A notice in the screen's bottom left corner when a game started outside Stroma plays its mods, whether Stroma is open
  or not. It never takes the focus, hides while the game covers the screen, and goes when the game ends. "Don't Show
  Again" on it (the Games: Notice setting) turns it off.

### Changed

- Stroma starts a game through Steam. Crimson Desert started directly quit and had Steam start it again (49 seconds
  later in the first live run); now it starts once.

### Fixed

- Stroma took Crimson Desert for ended as soon as that first start quit. It follows Steam's own record of running games
  now, with games started outside Stroma too.
- Launching another profile than the default, or Play Vanilla, would have played the default profile once Steam started
  the game again.

## [0.3.7] - 2026-12-15

### Changed

- Stroma's DLL in Crimson Desert's folder is `pdh.dll` now, a name no other mod loader uses (ASI loaders, DMM's and
  RED4ext all go by `winmm.dll`). The old `winmm.dll` is swapped for it at the next check or launch. Its file
  properties, and `StromaVFS.dll`'s, name Stroma and its version.

## [0.3.6] - 2026-12-15

### Fixed

- Crimson Desert still quit at launch with "StromaVFS.dll was not found": a program the game starts (its crash
  handler) was given Stroma's file system without the folder to find it in. It now finds it, and only programs inside
  the game's folder get it (Steam and others run as they are). Stroma's `winmm.dll` was taken out of the game's
  folder again until this release.

## [0.3.5] - 2026-12-15

### Fixed

- Crimson Desert quit at once when launched from Stroma: the ASI mods were loaded by hooking the game's entry point,
  which its protection checks. They now load at the game's first start-up call through its import table, and the
  game's code is never changed. Stroma's `winmm.dll` was taken out of the game's folder until this release.
- The Launch button showed on other tabs (Release Notes); it shows on a profile's tab only.

## [0.3.4] - 2026-12-15

### Changed

- Checking a game's files locks the window in a card like the sign-in page's (#41): after adding a game, Check Game
  Files, the check before a launch and Clean Up. It shows how much it has read and can be cancelled (what it read is
  kept, so the next check is quicker); then the result stays in the card, a clean folder or the files found with
  Clean Up... The status bar still shows the check.

## [0.3.3] - 2026-12-15

### Added

- Remove from Stroma... in a profile tab's right-click menu and the Command Palette, besides the Storage page.

## [0.3.2] - 2026-12-15

### Changed

- Adding a game checks its folder straight away, so a game already modded by other means (DMM, files copied in) is
  shown before its first launch, with Clean Up offered.

## [0.3.1] - 2026-12-15

### Added

- Crimson Desert's mods now reach the game through Stroma's virtual file system (#44). At launch, Stroma puts one
  small DLL of its own (`bin64\winmm.dll`, with a note `StromaVFS.toml` beside it) into the game's folder, so the
  default profile's mods also load when the game is started from Steam. The ASI mods load without an ASI loader, and
  what the game writes goes to Game Output. Both files leave the game's folder when the game is removed from Stroma
  or Stroma is uninstalled. Mods with packed data (`files\`) still wait for Stroma's loader.
- Play Vanilla, in the Command Palette and in a game's menus: the game without its mods.

## [0.3.0] - 2026-12-15

### Added

- Auto Update and Ignore Updates in a mod's right-click menu and its download's menu (#46). Auto Update (Premium)
  installs a mod's new file as soon as Stroma finds it, in place of the mod; Ignore Updates hides its updates, and its
  download shows that they are ignored. The choice is kept in the mod's `Mod.toml` and survives its updates.

## [0.2.9] - 2026-12-15

### Changed

- Moving a game to another drive shows its progress byte by byte, so a large file no longer holds the bar still, and
  Cancel stops in the middle of a file (#43).
- When Nexus Mods refuses your saved sign-in (a replaced or revoked API key), the Accounts icon shows a "1" badge and
  its menu offers "Sign in again to use Nexus Mods", as VS Code asks; the start-up warning notification is gone (#10).

## [0.2.8] - 2026-12-15

### Added

- Track All Installed Mods (Downloads' "..." menu, the Mods menu, the Command Palette): tracks every installed mod's
  Nexus page you don't track yet, after asking with the count, since each costs an API request (#47).

## [0.2.7] - 2026-12-15

### Added

- Mod rows mark a mod whose Nexus page you track (an eye) or endorsed (a thumbs-up), and a Nexus mod's right-click
  menu has Open on Nexus Mods, Track / Untrack and Endorse / Abstain from Endorsing (#47).

### Changed

- Your tracked mods and endorsements are asked of Nexus once a run: the Downloads view's Refresh no longer spends
  API requests on them; the Tracked section's own Refresh reads them again.

### Fixed

- The side bar's "..." button no longer shifts the title's buttons to the left (and dims itself) while its menu is
  open: it took the profile list's "Active" mark's style.

## [0.2.6] - 2026-12-15

## [0.2.5] - 2026-12-15

### Changed

- New Separator... adds its row right in the mod list, where the separator goes, and you type its name there, as
  New Folder does in VS Code's Explorer (it asked at the top of the window before). The mods below it show under it
  while you type; Enter adds it, Escape takes the row away.

### Added

- With a Premium account, "Update to ..." on a download downloads the new file from Nexus Mods and installs it, no
  browser step (free accounts still get the file's page, as Nexus gives them no download without it). The account
  card says so.
- A profile tab's right-click menu has its game's Launch Game, Check Game Files and Reveal in File Explorer (the
  game's folder in its library).
- Tracked mods: while you're signed in to Nexus Mods, the Downloads view has a Tracked section with the mods you
  track for the game, marked when installed; right-click one to open its page, show it in the mod list or untrack it,
  and right-click a download to track or untrack its mod. The account card lists it.
- After a game update, the mods that replace files it changed or removed keep a "game updated" note in the mod list
  (its hover names the update and the files) until their files change, as updating the mod does; Dismiss Update Note
  in the mod's right-click menu takes it away sooner.
- The Conflicts view's right-click menu has Reveal in File Explorer (Shift+Alt+R): a file opens where its mod keeps
  it (in the part the game takes it from), a mod its folder. Copy Path is now Copy Relative Path, as VS Code names the
  path in the game's folder it copies.

## [0.2.4] - 2026-12-15

### Fixed

- The Nexus API item shows in the status bar from the start: Stroma checks your sign-in with Nexus Mods when it opens
  (before, the item waited for the first request), and says so if Nexus Mods no longer accepts it, with a Sign In
  button.
- In the Notifications centre, the focus outline and hover of the last notification follow the centre's rounded
  corners instead of being cut off at the bottom.

## [0.2.3] - 2026-12-15

### Added

- The Nexus Mods API's requests left show in the status bar while you are signed in (on the right, "Nexus API" and
  today's count): its hover says how many are left today and this hour, of how many, and when each count starts
  again; a click opens Account Status. It follows every answer from Nexus Mods; right-click the status bar to hide it.

## [0.2.2] - 2026-12-15

### Added

- After signing in, Stroma says what your Nexus Mods account does in it (#46): "Signed in as <name>" with a Free or
  Premium badge, then what you get, and for a free account what Premium adds (no download speed cap), locked, with a
  link to Nexus Mods' Premium page. It shows in the welcome step, after signing in from the Accounts menu, and any time
  from Accounts > your account > Account Status....

## [0.2.1] - 2026-12-15

### Changed

- Signing in with a Personal API Key asks for the key where you are looking when you come back from the browser: in
  the welcome step itself (Continue with Nexus Mods turns into the key's box and Sign In), or in a dialog from the
  Accounts menu, instead of the input at the window's top edge. The box has the focus, so Ctrl+V pastes the key, and a
  key Nexus doesn't accept says so under it for another try.

## [0.2.0] - 2026-12-15

### Added

- Stroma installs as VS Code does (#27, #36): `StromaSetup.exe`, VS Code's User Setup wizard, puts it in
  `%LOCALAPPDATA%\Programs\Stroma` for the current user without admin rights, with a Start Menu folder, an optional
  desktop icon and Stroma libraries opening in Stroma. Opening a library's `Library.stromalibrary` from Explorer adds
  the library, also while Stroma runs. Running setup while Stroma is open asks to close it first. An update installed
  from inside Stroma shows its version in Windows' Apps list too.
- The first start welcomes you as VS Code's does (#36): sign in to Nexus Mods and pick a colour theme, seen live in
  the window. The sign-in step links Nexus Mods' terms and privacy statement, as VS Code's links GitHub's (#38). Stroma libraries already on the PC's drives (after a reinstall, or brought from another PC) are added
  by themselves.
- Add Library... and Find Libraries in the File menu (#36): add an existing library from anywhere, or look again for
  the libraries on this PC's drives.
- Adding a game asks where its mods live (#38): its drive's `StromaLibrary` (with the free space there), or a folder
  of your own. A folder of your own says once that another PC has to add it by hand, since Stroma only looks for
  libraries at drive roots.
- Adding a copy of a library Stroma already knows asks whether to keep it as a library of its own (#36), so a backup
  copy and the original never get mixed up.
- Uninstalling Stroma keeps your settings, sign-in and libraries, as VS Code keeps its data, and asks whether to
  remove them too (#36): the settings and Nexus Mods sign-in, or those and libraries, each library on its own, with
  its downloads kept if you like. The games are never touched.
- Check Game Files (#41): compares the game's folder with Steam's own record of the installed build, file by file,
  without signing in to Steam. Files changed, missing or not from Steam are listed in the log, and Clean Up moves them
  out into the game's library folder (`Found in Game Folder`, their paths kept) to look at, then lets Steam restore the
  game's own. After the first check only files changed since are read again.
- Storage (#39), in the Manage menu: every library this PC knows with the drive it is on, and each game's mods,
  downloads and profiles with the room they take, laid out as VS Code's Profiles editor. Right-click a library or a
  game to reveal it in File Explorer, copy its path, check its files or count its sizes again. Remove from Stroma...
  sends a game's mods and profiles to the Recycle Bin, its downloads too or kept, and leaves the game installed.
- Back Up... in Storage (#39) saves a game's mods, with its profiles and downloads if you like, into a plain `.zip`,
  showing its progress with Cancel; Import Backup... puts one back into any library. A cancelled backup leaves nothing
  behind.
- Move to Library... in Storage (#39) moves a game's mods, profiles and downloads to another library or a folder of
  your own: at once on the same drive, else copied with its progress and Cancel. Libraries on drives without room for
  it can't be picked.
- Forget Library... in Storage (#39): Stroma stops listing a library (one on a drive that's gone, say); nothing is
  deleted, and Add Library... brings it back.
- The first part of Stroma's own virtual file system (#14): the index of which mod's file wins each path, and how
  each folder lists with the mods in it, as Windows names and sorts files. Not used yet: it is what the game will see
  once the VFS is running.

- Right-click menus on mods, separators, downloads and profiles (#42), as VS Code's Explorer has them: enable or
  disable (all of a separator's mods, or every mod selected), choose a mod's parts, add a separator, move mods under a
  separator, show a mod or a download in File Explorer, rename in place (F2), delete (Del: mods and downloads go to
  the Recycle Bin, asked first; a separator's mods stay), duplicate a profile. Shift+F10 or the Menu key opens them
  from the keyboard.

- Launch Game (the tab strip's ▷, Ctrl+F5, a game's menu on the Storage page) runs the game with its mods (M3): the
  game's folder must be as Steam installed it (else nothing starts, and Clean Up is offered), mods that must be real
  files in the game's folder (Crimson Desert's ASI mods in `bin64`) go in for the session and come out after, and what
  the game or its mods wrote there moves to the game's Game Output folder, so the folder is as it was. A session cut
  short by a crash is undone at the next launch. The status bar turns VS Code's debugging orange while the game runs.
  Crimson Desert's packed mods wait for its loader: until then a launch with them says so and doesn't start.

- A launch waits when a name is a file in one mod and a folder in another (or in the game), and says which (#40).
- Stroma VFS milestones 2 to 6, without the review yet (#14): `StromaVFS.dll` serves mods' files to a program started through
  it, lists folders with the mods' files merged in, logs which mods' files were opened, puts the files the program
  makes or changes into Game Output (an existing file is copied on its first real write) and keeps what it deletes or
  renames on a deleted list, with nothing written to or removed from the game's folder or the mods; programs the
  game starts get the same view. Tested on a test program in CI, not used to launch games yet.
- Stroma VFS finds mods' files through 8.3 short paths (`PROGRA~2`) too, and a game folder given in its short form.

- Each profile opens in a tab of its own (#29): several profiles, of one game or several, open side by side, each
  with its own mod list; the tab says the game, and the profile too when the game has more tabs open. A profile picked
  in the side bar opens or switches to its tab; launching, installing and every edit work on the tab's profile, and
  the game's profile in use only changes when you say so. A new profile opens in its tab, a renamed one's tab follows
  it, a deleted one's closes. The Mod List tab from before opens as its profile's tab. File > New Tab... (Ctrl+N)
  picks any game's profile to open, so another game is a pick away; typing finds games by name too. As in VS Code,
  a profile clicked in the side bar opens in a preview tab (in italics) that the next one replaces; double-click it,
  pick Keep Open, drag it or change something in it to keep it. New tabs open next to the one you are on. The Welcome page's
  Recent lists the profiles you opened last, of every game, with an x to remove one and More... for the rest.
  In the side bar the profile shown says "Active", and the number after each profile explains itself on hover
  ("2 of 4 mods on").
- Nexus Mods' "Mod Manager Download" links download into Stroma (#10): started with an `nxm://` link (or handed one
  while it runs), Stroma downloads the file into the game's downloads with its progress in a notification (Cancel
  stops it, nothing half is kept), named as Nexus names it, then offers to install it. Setup offers to open these
  links with Stroma (#46), as do Settings (Windows: Nexus Mods Links) and connecting a Nexus Mods account; when
  another program has them, Stroma names it and asks first, and turning it off (or uninstalling) gives the links back
  to that program. Stroma only takes the links of the games it manages: another game's link goes straight on to the
  program that had the links before, and Stroma doesn't open.
- "Install with Stroma" in File Explorer's right-click menu of .zip, .7z and .rar archives (#36), offered by setup and
  in Settings (Windows: Archive Menu): installs the archive into the game Stroma shows, as Install Mod from File...
  does. On Windows 11 it is under "Show more options".
- After Steam updates a game, Stroma says which mods replace files the update changed or removed (#11), once per
  update, with the files in Output: those mods may undo the update's changes or no longer fit. It compares Steam's
  own record of the two builds, so nothing is read from the game but that record.
- The Conflicts view (#9): every enabled mod that shares files with another, the files it wins and loses and against
  which mods, laid out as VS Code's Search results. Show in Mod List and Copy Path from a row; the status bar counts
  the mods that overwrite others' files and opens the view, and each mod in the mod list notes how many files it
  overwrites or loses (a click shows them).
- The mod list stays fast however long it gets (#31): as VS Code's lists, it keeps only the rows in view in the page.

### Changed

- Stroma's core knows no game any more: what is Crimson Desert's (its facts and DMM's mod format) is a game plugin of
  its own, `src-tauri/plugins/crimson-desert`, on the plugin interface `stroma-game-api`, and written as the example
  for adding a game. Mods install as before. A folder alone in an archive is only kept as content when the game's
  plugin says so (Crimson Desert's `bin64\` and `files\`); for other games it is a wrapper, as it always was.

- One Stroma per PC with libraries for the mods, as Steam keeps its games in library folders (#36). Stroma's own data
  (settings, keybindings, how it was left, logs, tools) is in `%APPDATA%\Stroma`, as VS Code's is in
  `%APPDATA%\Code`, wherever Stroma.exe is. The games' mods, profiles and downloads are in libraries: a
  folder at a drive's root, marked by a `Library.stromalibrary` file, so a library copied to another drive or PC is
  found and works there. One library per drive, `StromaLibrary` at its root (#37): a new game goes into its own
  drive's library (made when there is none, Windows' drive too, which needs no admin rights). Libraries are known by their drive's volume, so a changed drive letter
  doesn't lose them. Notices about a bad place (a synced folder, Downloads, a network drive) are about libraries now.

- One Stroma at a time, as VS Code: starting it again while it runs brings the running one to the front (restored
  if minimized) instead of opening a second (#36).

- A game open in another Stroma (another PC or Windows user sharing the library, or a second build) can't be changed
  at the same time: Stroma says where it is open (#36). It is free again as soon as that Stroma quits, crashes
  included.

### Removed

- The setup page and the list of installs on this PC (0.1.0-0.1.41): Stroma installs as VS Code does, with a
  setup program (#27, #36). Setups made with them were test setups and aren't carried over.

## [0.1.41] - 2026-12-13

### Added

- Updating a Stroma that is open from a newly downloaded Stroma.exe no longer asks you to close it first: the setup page asks whether to update it, and it restarts in the new version where its window was. Open It on a running Stroma brings its window to the front.
- Quitting Stroma with an update ready installs it, so the next start is the new version, as VS Code does.
- An update that waits for a restart is replaced by a newer one when it comes out.
- Once a version is two months old, a banner under the title bar reminds you to update (at most once a month), as VS Code's does. Settings: Update: Show Outdated Build Reminder, and Update: Show Release Notes and Update: Title Bar, as VS Code's.
- The Settings page shows on/off settings as checkboxes, as VS Code's.

## [0.1.40] - 2026-12-13

### Changed

- Nothing new for you in this one: it tests updating while Stroma runs.

## [0.1.39] - 2026-12-13

### Fixed

- A menu's border no longer flickers as it opens: it stayed faint while the menu grew in and sharpened at the end. The menu now grows in as VS Code's does, its frosted background and its content each on their own.

## [0.1.38] - 2026-12-13

### Fixed

- Menus behind a button (every "...", Manage, Accounts, the Settings gear and filter, the Output gear, the notification centre's) open the moment the button is pressed, as VS Code's do, instead of when it is let go.

## [0.1.37] - 2026-12-13

### Added

- Views merge as VS Code's do: drag a view's tab onto another view and the two share the part as panes (side by side in the panel, stacked in the side bars), each with its header to drag it out again. A grey overlay shows which half it lands in.
- The activity bar takes views: drop the Output or Download view there and it gets its own icon and opens in the side bar; its items can be dragged into a new order, and a view's icon out to the panel or the secondary side bar.

### Fixed

- The Settings page no longer jumps when a setting is right-clicked or its gear is used: its list scrolls under the header, as VS Code's does, instead of the whole page moving to show it (which also kept a long list from scrolling).

## [0.1.36] - 2026-12-13

### Added

- The Output view's "Set Log Level..." (the gear, as VS Code's): Trace to Off for this session, and Set As Default for the level Stroma starts with (the new Developer: Log Level setting).

### Changed

- Stroma.exe lives in its Stroma folder, beside Library and System. An install from before moves itself in when it starts (the old Stroma.exe beside the folder goes; a shortcut to it needs pointing at the new place).

### Fixed

- The panel's title lines up as VS Code's: the tab label, the filter, the channel picker and the buttons were each half a pixel off its centre line.
- Menus are as wide as VS Code's: every row keeps room for a shortcut, as VS Code's do, and shortcuts are in the menu's 13 px.
- Menus open as VS Code's: from the corner at the click (a menu opening upwards grows from its bottom edge, not its top), and submenus show at once.

## [0.1.35] - 2026-12-13

### Fixed

- The taskbar icon is the app icon's own frame for the taskbar's size, smooth, as VS Code's: the window no longer carries a 32 px icon that Windows shrank with hard edges.

## [0.1.34] - 2026-12-13

### Fixed

- The taskbar icon fills its square as VS Code's does: every size of the app icon is drawn edge to edge (Windows shrinks the largest to the taskbar's size, and its margin made the logo small and rough).
- The logo in the title bar and on tabs is the smooth 16 px image again.

## [0.1.33] - 2026-12-13

### Changed

- The logo is drawn as VS Code draws its own: in the title bar and on tabs the drawing itself at 16 px, and the app icon in VS Code's sizes (16, 20, 24, 32, 40, 48, 64 and 256 px).

## [0.1.32] - 2026-12-13

### Fixed

- The logo in the title bar and on tabs is the app icon's own 16 px image, as smooth as the taskbar's.

## [0.1.31] - 2026-12-13

### Fixed

- The logo looks as it did before 0.1.30 again: that release's sharper logo came out jagged.

## [0.1.30] - 2026-12-13

### Fixed

- The logo in the title bar and on the Welcome tab is crisp again instead of jagged.
- Text or a placeholder too long for an input box (such as Output's filter) ends in "...", as in VS Code.

## [0.1.29] - 2026-12-13

### Added

- Drag editor tabs to reorder them, as in VS Code: a tab rested on during a drag opens.
- View tabs that don't fit fold into an "Additional Views" (...) item whose menu opens them, as in VS Code.
- A maximized Secondary Side Bar stays maximized after a restart, as in VS Code; Restore brings back what showed
  before.

### Changed

- A dragged view's tab follows the pointer as a picture of the tab itself, from its top-left corner, as in VS
  Code.

### Fixed

- When a view is dragged out of a part, the view left there shows as open.

## [0.1.28] - 2026-12-13

### Added

- Corner handles where the sashes meet, as in VS Code: drag the spot where the panel's edge meets a side bar's to
  resize both at once; double-click it to put both back.
- Drag Output and Download between the panel and the secondary side bar by their tabs, or reorder them; where they
  live is remembered. "View: Reset View Locations" puts them back.
- Output's filter moves below its title when the view is narrow, as in VS Code.

## [0.1.27] - 2026-12-13

### Added

- Maximize Secondary Side Bar, as in VS Code: the button beside Hide (or the command palette) gives the secondary side
  bar the editor's room; Restore, Ctrl+W or showing the side bar or panel brings the layout back.

### Fixed

- The secondary side bar with nothing in it shows "Drag a view here to display." as VS Code does, without a stray
  separator before its buttons.

## [0.1.26] - 2026-12-12

### Added

- Updates in the Downloads view (#10): an Updates section lists installed mods with a newer file on Nexus Mods, found
  by the author's file groups rather than version numbers, with "Update to <version>" on the row and the page. A
  page's Changelog tab shows its files' changelogs, what is new since your version first.

## [0.1.25] - 2026-12-12

### Added

- A download's page in the Secondary Side Bar (#10), as VS Code's extension page: click a row in the Downloads view
  to see the mod's picture, author, endorsements and summary, install or reinstall it, and every file of it you have
  downloaded, each with its own Install.

## [0.1.24] - 2026-12-12

### Added

- The Downloads view (#10), as VS Code's Extensions view: the game's downloaded archives by Nexus Mods page, with
  each page's picture, name, summary and author, a search box, Not Installed and Installed sections, and Install
  from a row. The downloads folder can be changed for this PC (Change Downloads Folder... in the view's "..." menu).

## [0.1.23] - 2026-12-12

### Added

- Panel position, as in VS Code (#32): the panel can sit below, above, left or right of the editor, from
  View > Appearance > Panel Position, the panel title's right-click menu or the command palette. Remembered between
  starts.

## [0.1.22] - 2026-12-12

### Added

- Panel alignment, as in VS Code (#32): the panel can run under the editor only (Center), out to the left or right
  edge, or under everything (Justify), from Customize Layout, View > Appearance > Align Panel or the command palette.
  Remembered between starts.

## [0.1.21] - 2026-12-12

### Added

- The side bar can move to the right of the editor, as in VS Code (#32): Customize Layout's Primary Side Bar Position,
  View > Appearance > Move Primary Side Bar Right, or the side bar's right-click menu. The activity bar goes with it
  and the secondary side bar takes the left; it is remembered between starts.

### Fixed

- With the activity bar hidden, the side bar now has all four corners rounded and its full border.

## [0.1.20] - 2026-12-12

### Added

- Customize Layout, as VS Code's (#32): the title bar's first layout button (or "Customize Layout..." in the command
  palette) lists what can be shown or hidden (menu bar, activity bar, both side bars, panel, status bar) and where the
  command palette opens (top or centre), with Restore Defaults.
- View > Appearance, as VS Code's: the menu bar, side bars, status bar and panel toggles, and Activity Bar Position
  (Default or Hidden).
- The title bar's right-click choices (menu bar, command center, navigation, layout controls, and layout buttons
  hidden one by one) are remembered between starts.

### Fixed

- An entry in a submenu's submenu did nothing when clicked.
- The secondary side bar is 4 pixels narrower, as VS Code's: the gap to the window's edge comes out of its width.

## [0.1.19] - 2026-12-12

### Added

- The Secondary Side Bar, as VS Code's (#32): a card right of the editor, shown and hidden with Ctrl+Alt+B, View >
  Secondary Side Bar or its title bar toggle, resized with its sash and remembered between starts. It stays empty
  until the Downloads view puts the mod pages there.
- The title bar's Toggle Panel button, between the side bar's and the secondary side bar's, as in VS Code.

## [0.1.18] - 2026-12-12

### Fixed

- Choosing an entry in the Accounts menu (such as "Sign in with Nexus Mods") did nothing: the menu failed while closing
  and its entry never ran (#32).

## [0.1.17] - 2026-12-12

### Added

- The Accounts item above the Manage gear (#32), as VS Code's: "Sign in with Nexus Mods", then the account's picture
  and an "<name> (Nexus Mods)" submenu with Sign Out (asked first). Until Nexus registers Stroma, signing in takes a
  personal API key, as VS Code's GitHub sign-in falls back to a personal access token: Nexus's API Access page opens
  and an input box takes the key, which Nexus checks and Windows' credential store keeps. Menus get VS Code's
  submenus, and input boxes its prompt line ("Press 'Enter' to confirm your input or 'Escape' to cancel").

## [0.1.16] - 2026-12-12

### Added

- Installing shows in the status bar as background work (#5), as VS Code shows an extension installing:
  "Installing Mods: Cool Mod.zip (2 of 5)".

## [0.1.15] - 2026-12-12

### Added

- ASI mods for Crimson Desert install into the mod's `bin64` folder, where the game loads them (#5): an `.asi`,
  ReShade `.addon64` or `.dll` at an archive's top goes there with its `.ini` files, files named as it and the folders
  it reads beside itself (`fonts`, `Outfit Manager`); game folders, DMM patches and readmes stay where they are.

## [0.1.14] - 2026-12-12

### Added

- The install dialog finds the mod on Nexus Mods (#5) by the archive's MD5, without signing in: the page's picture
  fades in, and a line names the page (a link), the file and its id, the endorsements and a newer version when there
  is one. On install the picture is saved into the mod's folder. Every install also reads the mod's Nexus id (and
  file id) from the download's .meta notes or from Nexus's file name, offline, into Mod.toml.

## [0.1.13] - 2026-12-12

### Added

- Mods with parts install as one mod (#5): a DMM pack's modules (True Double-Jump's toggles, Arc HUD Reforged's
  pieces) and variants (folders that replace the same files, as DamiElf's six bodies) stay in their own folders inside
  it. An install dialog over the window asks which to use, with checkboxes for modules (a required one stays on) or
  radios for variants. In the mod list such a mod opens like a folder to show its parts, ticked per profile, and its ⚙
  opens the dialog again.

## [0.1.12] - 2026-12-12

### Added

- Crimson Desert mods made for DMM install as the game expects (#5): DMM's `files\`, `raw\` and numbered group
  folders are joined into game paths (folders of packed .paz/.pamt files kept as they are), and the title, version,
  author and description from the mod's manifest go into its Mod.toml; the mod is named by that title.

## [0.1.11] - 2026-12-12

### Fixed

- Stroma's window no longer flickers at start-up while its contents are still being built: it stays hidden until the
  workbench (or the setup page) has drawn as it was left, then shows at once, as VS Code's window waits for
  ready-to-show.

## [0.1.10] - 2026-12-12

### Added

- Installing mods from rar archives (#5). They are unpacked by 7-Zip, which Stroma downloads into
  Stroma\System\Tools on its first start (or when a rar archive is installed without it) from 7-Zip's own releases,
  checked against the exact file Stroma expects. The status bar shows background work like this as VS Code does: a
  spinning icon with "Setting up 7-Zip: Downloading (45%)".

## [0.1.9] - 2026-12-12

### Added

- Installing mods from 7z archives, as from zip ones (#5).

## [0.1.8] - 2026-12-12

### Added

- Installing mods from zip archives: Install Mod from File... (Mods menu, the command palette, and the Mods view's
  "..." menu) picks one or more, or drop them onto the window. Each becomes a mod named after its archive, at the
  bottom of the load order and off; a folder wrapping all of an archive's files is unwrapped. The archive stays where
  it was; the mod's Mod.toml records where it came from. When a mod of that name is installed already, Stroma asks:
  Replace (it keeps its place and whether it is on; the old files go to the Recycle Bin) or Keep Both.

## [0.1.7] - 2026-12-12

### Fixed

- An update whose download fails or whose signature doesn't match no longer leaves the Update button and the gear's
  badge behind, nor stops the hourly checks: Stroma is back to "no update" and tries again at the next check. Check
  for Updates... now says why it failed.

## [0.1.6] - 2026-12-12

### Added

- The notification centre behind the status bar's bell, as VS Code's: every notification stays there until it is
  cleared, also after its toast hid. The bell shows a dot for new ones and its hover counts them; a click opens the
  centre (also Notifications: Show Notifications, Ctrl+K Ctrl+Shift+N). There: Clear All Notifications, Up / Down
  through them, Delete to clear one, Escape to close.
- Do Not Disturb (the centre's bell-slash button, or Notifications: Toggle Do Not Disturb Mode): only errors show as
  toasts, everything still goes to the centre; the bell shows it. Remembered in State.toml.
- Notifications position (Settings, or the centre's Configure Notifications Position...): bottom right, bottom left
  (the bell moves to the status bar's left end) or top right (the bell moves to the title bar).

### Changed

- Escape hides the toasts; the notifications stay in the centre. Delete or the close button clears one.

## [0.1.5] - 2026-12-12

### Changed

- No more gap or jump when one Stroma hands over to the next (Set Up Here, a suggested or chosen folder, Update It /
  Open It, Restart to Update): the old window stays until the new one has drawn, which then shows centred where the
  old one was (or where it was left) as the old one closes. If the new one fails to start, the old one says so and
  stays usable.

## [0.1.4] - 2026-12-12

### Added

- A downloaded Stroma.exe finds Stroma already set up on this PC: the setup page lists each install with Update to
  <version> (this exe takes its place, its mods, profiles and settings kept) or Open It, then starts it. An install
  that is running is left alone until it is closed. Each install records itself in
  %LOCALAPPDATA%\Stroma\Installs.toml (only its exe and version), the one file Stroma writes outside its folder.

### Changed

- Placement warnings never give a folder on Windows' drive as their example.

## [0.1.3] - 2026-12-12

### Changed

- The setup page opens at VS Code's size for a window with no folder (1200 x 800); once set up, Stroma opens at VS
  Code's default size (1440 x 900).
- The setup page never suggests a folder on Windows' drive: after the Steam libraries come Games\Stroma folders on the
  PC's other local drives.

## [0.1.2] - 2026-12-12

### Added

- When the folder is a bad place, the setup page suggests better ones, one click each: next to a Steam library with
  games (most games first, so mods sit on the games' drive) and a Games\Stroma folder of its own. Picking one makes
  the folder, copies Stroma there and starts it.

## [0.1.1] - 2026-12-12

### Changed

- The first run asks on a setup page in Stroma's window, in the Welcome page's style, instead of a Windows dialog:
  the folder, what goes there, and what is wrong with it; Set Up Here starts Stroma in its new workspace, Choose
  Another Folder... copies it to the folder picked and starts it there.
- Stroma loose in Downloads, the Desktop, Documents, Pictures, Music, Videos or the user's own folder is warned about
  as at the root of a drive: it would put its folder among your files.

## [0.1.0] - 2026-12-12

### Added

- Stroma sets itself up and keeps itself up to date (#27). Started in a folder without a workspace it asks "Set up
  Stroma in this folder?" (Set Up Here, Choose Another Folder..., Cancel), with the reasons when the folder is a bad
  place (Program Files, a synced folder...); another folder gets its own copy of Stroma.exe, started there. Without
  WebView2 it says so and offers the download. Updates as VS Code's: checked 30 seconds after start and every hour,
  downloaded in the background, checked against Stroma's signing key, and applied with Restart to Update, which
  starts the new version. The Manage gear shows VS Code's badge (a progress ring while checking or downloading, a 1
  when an update is ready) and its menu Check for Updates... / Restart to Update; the title bar shows the update too.
  Settings > Update > Mode (none, manual, start, default) as VS Code's `update.mode`.
- Release notes as VS Code's: after an update to a new major or minor version the tab "Release Notes: <version>"
  opens with that version's changes; Help > Show Release Notes opens it any time.

- Context menus as VS Code's (#34), from a right-click, Shift+F10 or the Menu key: an editor tab's (Close, Close
  Others, Close to the Right, Close All), the status bar's (Hide Status Bar, every item ticked, Hide '<item>'), the side
  bar title's (its sections ticked, Hide Primary Side Bar), a section header's (Hide '<section>', the sections) and a
  profile's (New Profile..., Rename... F2, Delete). What they hide is kept in State.toml. New commands as VS Code's:
  Close Editor (Ctrl+F4 / Ctrl+W), Close All Editors (Ctrl+K Ctrl+W) and Toggle Status Bar Visibility (View > Status
  Bar).
- Keyboard and screen reader access as VS Code's (#25): every toolbar is one Tab stop, its buttons reached with the
  arrow keys (wrapping; the last one used keeps the stop) and named for screen readers; the activity bar's Manage gear
  and the status bar are Tab stops (in the status bar Left / Right move through its items, Escape goes back to the
  bar, which is read out as it changes); the Profiles list is one stop, Up / Down move through it, F2 renames and
  Delete deletes the profile; breadcrumbs are one stop; the open editor tab's close button is reached with Tab. The
  window is an application to screen readers, with VS Code's roles and names for its parts. The window's own buttons
  and the section headers' buttons stay out of the Tab order, as in VS Code. The status bar's focus ring takes its
  own colour.
- Keyboard Shortcuts, as VS Code's (#22): "Preferences: Open Keyboard Shortcuts" (Ctrl+K Ctrl+S, or the Manage
  gear) opens the page in the modal: every command with its keys, source (Default / User) and title, VS Code's
  search (words, a quoted key, `@command:`, `@source:user`), Record Keys (Alt+K) and Sort by Precedence (Alt+P).
  Double-click, Enter or the pencil opens VS Code's key box to change a command's keys (chords too); the context menu
  has Copy, Copy Command ID, Copy Command Title, Change / Add / Remove / Reset Keybinding and Show Same Keybindings;
  "Preferences: Add Keybinding" is Ctrl+K Ctrl+A. Changes go to System\Keybindings.toml (commented, VS Code's rules:
  `-command` removes a default); a hand edit applies at once, and a line that can't be read is named in a
  notification. "Preferences: Open Keyboard Shortcuts (TOML)" opens the file.
- Chords as VS Code's: after the first key the status bar says "(Ctrl+K) was pressed. Waiting for second key of
  chord...", and a second key no command has "The key combination (Ctrl+K, X) is not a command.". Every menu, hover
  and the palette shows the keys in force. Color Theme is Ctrl+K Ctrl+T and Add a Game Ctrl+K Ctrl+O (Open
  Folder's), as in VS Code, so the empty editor's watermark lists three shortcuts, as VS Code's does at least.
- The activity bar's gear is VS Code's Manage menu: Command Palette, Settings, Keyboard Shortcuts, Color Theme.

- The panel under the editor with the Output view, as VS Code's (#24): this run's log as VS Code's output editor
  shows it (Consolas, wrapped lines, the log colours for dates, levels, strings and numbers), new lines scrolling into
  view. View > Panel (Ctrl+J) shows and hides it, View > Output (Ctrl+Shift+U) too, with the focus in the log. Its
  strip has VS Code's actions: the filter box (text to find, `!text` to leave out, several separated by commas;
  matches highlighted; Ctrl+F goes there) with More Filters for the levels shown, the channel (Stroma), Clear Output,
  Turn Auto Scrolling Off / On (a click on a line above the last turns it off, on the last line on, as VS Code's smart
  scrolling), and "..." with Open Log File and Open Logs Folder; then Maximize Panel and Hide Panel. Its top edge
  drags it taller or shorter (dragged nearly shut it closes; a double-click puts it back to 300 px), and whether it
  shows, its height and maximised state are kept in State.toml.

- "Preferences: Open Settings" (Ctrl+,) opens Settings in a modal over the window, as VS Code 1.147 does: 80% of the
  window (at most 1400 x 900), centred below the title bar, on a backdrop that dims everything else; the window's own
  buttons stay usable, dimmed. Its header has the title, "Open Settings (TOML)" (Settings.toml in the app Windows opens
  it with, or Windows' "How do you want to open this file?" when .toml has none, as Explorer does; also in the command palette as "Preferences: Open User Settings (TOML)") and Close; Escape or a press on
  the backdrop closes it too. While it is open, Tab stays inside it, the window's shortcuts are held back as in VS Code
  (the command palette, Ctrl+B, Find; Ctrl+, and the menus' Alt keys still work), and closing it puts the focus back
  where it was. Its header drags it around the window (snapping back to the centre within 20 px; the next opening
  finds it where it was left), and the title bar's empty space still moves or maximises the window under it. Its
  edges and corners resize it, as VS Code's (at least 400 x 300, kept inside the window; a double-click on an edge
  puts that side back to the default size), and its place and size are kept in State.toml (`[modal]`). Maximize (its
  header button, or a double-click on the header) fills the window but for 8 px each side; putting it back returns it
  to where it was, and a double-click on a resized one puts it back to the default.
- The Settings editor in it, as VS Code's (#21): the search box and the "User" tab, then a row per setting with its
  title, description and control; Color Theme and Startup Editor as VS Code's dropdowns (the default value marked, the
  highlighted value's description under the list), applied at once and remembered in Settings.toml. The rows can be
  walked with the arrow keys. A setting Settings.toml sets has VS Code's modified bar; each row's gear (or a right-click on
  the row, or Shift+F9) opens Reset Setting, Copy Setting ID and Copy Setting as TOML. Search, as VS Code's: every word typed must be
  in the setting's id, name, description or values; `@modified` and `@id:` filter (also from the Filter button); the
  count of settings found, Clear, and "No Settings Found" (with "Clear Filters" when filtering). Escape closes
  Settings, from the search box or a menu too, as VS Code's; Down / Up move between the search box and the rows; Ctrl+F goes back to it. Dismissed
  Notices lists the notices you chose not to see again by name, each with "Show Again" (it shows at the next start).
- Settings.toml holds only the settings you set, as VS Code's settings.json (#21): a setting changed in the app adds
  its line with its note, and one put back to its default (or Reset Setting) takes its line out.
- Settings.toml edited by hand while Stroma runs applies at once (#21); a value that doesn't fit is told once and
  means its default, and a file with a mistake (half typed, say) leaves the settings as they were until it is fixed.

- The Dark High Contrast and Light High Contrast colour themes, as VS Code's: no fills where it has none, and its
  outlines instead - a selected row dotted, the active activity bar item solid, anything hovered dashed, all in its
  contrast colour; parts, fields and buttons framed. Measured part by part against VS Code live (#28).

- The Light+ colour theme, and the command palette's "Preferences: Color Theme" to choose it, as VS Code's: grouped
  ("light themes", "dark themes"), the current theme active, each theme previewed as the arrows reach it, the old one
  back on Escape; the choice is kept in Settings.toml (`color-theme`). Every colour comes from VS Code itself, read live
  per theme (`tools/parity/checks/theme_dump_bg.py`) and mapped token by token (`tools/themes/gen_themes.py`, which
  proves the mapping by reproducing Dark+ exactly); High Contrast follows (#28).
- Quick picks can start on a chosen item, preview the active one as it changes, undo it when cancelled, and show
  VS Code's group separators (a line and the group's name at the row's right end).

- The sash grips (the three dots) hide 2 s after the pointer last moved and come back when it moves, fading out over
  0.3 s, as VS Code's do (it marks its workbench `data-sash-grippers-hidden`; typing doesn't bring them back) (#18).

- The Welcome page is a tab of its own, as in VS Code (#33): Help > Welcome opens it at any time, and it opens at
  start-up when no tab was left open (Settings.toml `startup-editor`, set by its "Show welcome page on startup"
  checkbox). Its Start list has Add a Game, Open Mod List and New Profile (the ones that apply), and Recent lists the
  game's profiles: picking one opens it. Before, it only showed while no game was set up.
- An editor area with no tab open shows VS Code's watermark (#33): Stroma's logo pressed into the background and
  the shortcuts below it (Show All Commands, Toggle Primary Side Bar: the commands that have a shortcut), each a click
  away; with no tab there is no tab row either (nor its Launch button), as in VS Code. The command palette's own
  command is now called Show All Commands, as in VS Code (its menu entry stays
  Command Palette...).

- The Nexus Mods framework in the core (#10, #32), ahead of Nexus registering Stroma: signing in through Nexus's own
  OAuth 2.0 sign-in with PKCE in the browser, back to Stroma on a loopback address (`127.0.0.1`, a port picked for the
  sign-in); the tokens and the account (name, picture, Premium) kept in Windows' credential store, never in Stroma's
  files; renewing and revoking them; one HTTP client for every request, with Nexus's `Application-Name` /
  `Application-Version` headers, its rate limits and 429s; and reading "Mod Manager Download" (`nxm://`) links. No
  API key is ever asked for or used. A build without Stroma's client id says it can't sign in yet.

### Changed

- A deleted profile goes to the Recycle Bin (unless Windows is set to delete files at once), so it can be restored,
  and Delete Profile asks in Windows' own dialog, as VS Code's does; a profile copy is made aside and moved into place
  once whole, so a copy cut short never shows as a half profile (#23).
- Error messages name files from the folder Stroma.exe is in (`Stroma\System\Settings.toml`), not by their full path,
  and leave out Windows' error numbers (the log keeps them); a save that fails names the file, not its temporary copy
  (#23).
- Settings.toml's notes list each setting's values with what each does, the default marked; they come from the
  same list of settings the Settings page will show, so the two can't disagree (#21).
- Stroma opens the way it was left (#20), as VS Code does: the window's size, place and maximised state (on this PC:
  `System\This PC\Window.toml`, checked against the screens, so a window on a screen that's gone opens at the default
  place), and the side bar's width and visibility, open sections, tabs, the command palette's place and the find
  history (in the workspace: `System\State.toml`, readable and commented).
- The title bar has VS Code's update button (before the layout buttons): "Update" as a blue button when an update is
  there or ready, "Downloading..." with a progress line, "Restarting...". Nothing checks for updates yet (#27); the
  developer command "Developer: Simulate Update" walks it through its states.
- The interface is rebuilt from VS Code 1.146's own source (with its defaults: Modern UI on), part by part, and checked
  against captures of the running VS Code: colours and sizes from its theme and CSS instead of measured values, its
  DOM structure and behaviour. `docs/VSCODE-PARITY.md` lists every value with its source.
  - Cards with real borders and 8 px corners; the activity bar and the side bar are cards of their own.
  - Title bar: VS Code's three columns, the command center as VS Code 1.146 shows it, the menu bar with Alt and
    arrow keys, drop-down menus (File, Edit, Mods, View, Help) and the title bar's own right-click menu.
  - Activity bar, side bar sections (normal case, 28 px, keyboard), the resize handle (grip, snapping closed).
  - Editor tabs in Modern UI's connected style (shoulders, hover pills, dividers), breadcrumbs.
  - The mod list as a VS Code tree: 22 px rows, focus and multi-selection, keyboard, type to jump, checkboxes,
    indent guides, drop feedback.
  - Find box, status bar (purple until a game is set up), notifications (glass, newest on top, timeouts), hovers,
    quick input (VS Code's matcher), welcome page, overlay scrollbars everywhere.
  - Codicons at VS Code's own version (0.0.46-51, as VS Code 1.147 ships; reviewed against 1.147: nothing else Stroma
    shows changed).
- The core, audited and tidied: names from the interface or a hand-edited file are checked before they become paths
  (a profile named `..\..\x` or `C:\Windows` is refused) and matched to folders without regard to case, as Windows
  does. Each kind of file is read and written one way (with its comments), Steam is read once instead of on every
  edit, and a profile change always leaves `Game.toml` naming a profile that exists.
- The interface, audited and tidied, with no change to how it looks (checked pixel for pixel): every action is one
  command shared by the menus, the command palette and the keyboard; keyboard movement, drags, sashes and input boxes
  each have one shared implementation; the menu bar is its own component; the mod list's row logic is a tested module;
  the last literal colours became theme variables. Unit tests for the interface run with `npm test` (vitest).

### Fixed

- Settings.toml is treated as your own file, as VS Code treats settings.json: a value that doesn't fit (a theme name
  mistyped) falls back to its default by itself, with a notification naming it and "Open Settings (TOML)", instead of
  every setting going back to its default; a change made in the app changes only its own line, so your comments and
  other lines stay (they used to be dropped); and a file with a mistake is never written over (a change made in the
  app is refused with the line to fix, and shows as it was again). Before, the next change in the app replaced a
  mistyped file with the defaults.
- Pressing a sash (the side bar's, the find box's edge) no longer takes the keyboard focus away from where it was,
  as in VS Code.
- Started from a VS Code terminal, Stroma no longer passes VS Code's `ELECTRON_RUN_AS_NODE` on to the apps it opens:
  VS Code itself then started as plain Node and quit, so files meant for it (Settings.toml) never opened.
- The matched letters in the command palette's selected row take VS Code's `list.focusHighlightForeground`: in Light+
  they were dark blue on the blue selection.

- With reduced motion (Windows' animation effects off) neither the sash's highlight nor its grip fades, as in VS Code
  (#18).

- A list's scrollbar shows for half a second whenever what it scrolls changes size, as VS Code's does (the command
  palette opening, a filter narrowing it, a side bar section folding), not only on a scroll or with the pointer over it
  (#18).

- The activity bar's highlight (the selected view and the hovered items, the Settings gear included) is centred on its icon, as VS Code draws it: it sat 2 px too high.

- A notification under the pointer takes VS Code's list hover fill, as VS Code's toasts do (they are rows of its
  notifications list).

- The welcome page's text is VS Code's (checked live against it): its title, subtitle and headings in Modern UI's
  sizes and weights (26 and 18 px, semibold), the subtitle's space below it, the Start and Recent sections right
  under the header, and the links 2 px in from the headings.

- Scrollbars behave as VS Code's (checked live against it): the bar starts fading the moment the pointer leaves
  instead of half a second later; a scrolled list, the side bar and the command palette show VS Code's shadow under
  their top edge; the wheel moves 50 px per notch as in VS Code (it was the browser's 100 px), with Shift for
  sideways and Alt for five times as far; the side bar glides when scrolled with the wheel, as VS Code's does; the
  welcome page scrolls without a visible bar, as VS Code's.

- Frosted glass (menus, quick input, hovers, notifications) is VS Code's (80 %, the default of its opacity setting), and turns solid
  when Windows' transparency effects are off, as in VS Code.
- The command palette's size as VS Code's: 602 px wide with its border, a 2 px strip above the list, and a list as
  tall as VS Code's for the window (40 % of its height) instead of a fixed 20 rows.
- Menus behave as VS Code's (checked against a VS Code sandbox): Left / Right open the next menu with its first item
  highlighted, leaving the menu bar gives the focus back, and right-click menus open just below the pointer and flip
  left near the window's edge instead of sticking out past it.
- Right-clicking the title bar does what it does in VS Code: Windows' own window menu on the empty bar and the app
  icon, the title bar menu (now with Navigation Controls) on menu titles and arrows, a layout button's own menu, nothing
  on the search box. In an inactive window the search box dims as VS Code's; the pressed toolbar colour matches.
- Window buttons as VS Code's (Windows' own, measured live): lighter hover that fades in, a pressed state, the
  classic close red; the title bar sits on the same rows as VS Code's.
- The menu bar's drop-downs have no shadow, as VS Code's (only right-click menus cast one).
- Menu items show the hand cursor (disabled ones and the menu bar's titles keep the arrow), and the search box in the
  title bar no longer fills on hover: both as VS Code does (checked live).
- Every icon button has VS Code's 4 px corners (Modern UI rounds all action buttons alike; some of ours had 6 px).
- Editor tabs keep the close button's room when not hovered, so a tab no longer widens under the pointer, and
  clicking a tab (or Enter on it) puts the focus in the editor, as in VS Code.
- The mod list's indent and indent guides sit where VS Code's tree puts them (8 px further in).
- The mod list's keys work as in VS Code's Explorer: arrows, Home / End, paging and typing move the focus without
  changing the selection; Shift+Up / Down add to it (or drop going back), Escape clears it in two steps, Ctrl+Left
  folds every group, Ctrl+Shift+Enter adds or removes one row; typed letters reset after 0.8 s. A mod selected in a
  group that folds stays selected.
- The mod list's checkboxes as VS Code's tree checkboxes: where a chevron would be (mods no longer have an empty
  twistie before them), the tick in the same place, and unchanged in a selected row.
- The find box: VS Code's height, button sizes and icon colour, its text inset, and its search history (Up / Down in
  the field, with the "⇅ for history" hint).
- Side bar section headers no longer light up under the pointer, as VS Code's don't.
- Activity bar: with the side bar hidden no item stays highlighted; the arrow keys stop at the ends instead of
  wrapping, and Right / Down past the last view reach the Settings button (Up / Left come back), as in VS Code.
- Side bar sections open and close on VS Code's own easing curve, and the resize handle shows the "can only grow"
  pointer while the side bar is closed.
- Tooltips: the status bar's look like every other (3 px corners, a gap and the pointer, as in VS Code); a tooltip
  stays a moment after the pointer leaves (it comes back without a delay), and only keys that do something else
  hide it (not Shift, Ctrl or Alt alone, not a shortcut).
- Notifications as VS Code's: no extra OK button (× clears a toast; Delete too), so most are a single compact row
  whose × shows on hover; Don't Show Again is the primary button; VS Code's width; a toast's time no longer pauses
  under the pointer but starts over if the pointer is on it when the time is up; they slide in on VS Code's curve.

- Editing the mod list no longer resets the editor tabs, and closing the Mod List tab leaves VS Code's empty editor
  (it used to keep showing the list, and the next edit brought the tab back). Clicking a profile opens it again.
- A new notification no longer restarts the others' timers, so a stream of errors can't keep old ones up forever.
- A tooltip no longer appears in the corner for a button that went away during its delay.
- Answers from the core apply in order: a slow answer can't replace a newer mod list, and a failed one no longer
  shows the welcome page although games exist.
- Dragging a scrollbar no longer leaves listeners behind, and a drag in the mod list ends cleanly if the list goes
  away mid-drag.
- Notification ids can't collide (two in the same millisecond replaced each other).

- A load order that lists a mod or separator twice (a hand edit) no longer breaks the mod list: the later entry is
  dropped, and the log says so.
- A game whose `Game.toml` is broken no longer hides the other games; one whose active profile is gone opens on its
  first profile instead of failing.
- When the workspace can't be set up, every command says why instead of failing without a message.
- Deleting the active profile switches to another one first, so a failed delete can't leave the game without one.
- A profile copy that fails half way is removed again; a file that can't be read during the copy stops it with an
  error instead of being skipped.
- Dismissing a notice whose setting can't be saved no longer acts as if it was saved.

### Added

- The command palette (and every quick input) can be dragged by its top, with the grab cursor, as in VS Code: it
  snaps to the top, a quarter down and the centre, stays clear of the window buttons, and a double-click puts it back.
  Docked at the top, it hides the title bar's search box under it, as VS Code does.
- The command palette shows shortcuts as VS Code's keycaps at the right end of each row.
- The command palette opens with Ctrl+Shift+P or F1, as in VS Code; it lists every command that can run now. Mods >
  Mod List opens the mod list again after its tab was closed.

- Project set up: Tauri 2 with a Rust core and a Svelte 5 + TypeScript interface.
- Stroma's logo: three solid layers in VS Code's blues, drawn on a 16 px grid so it stays crisp at 16 px
  (assets/logo.svg), as the app icon and in the title bar.
- Window shell in VS Code's Dark+ look: own title bar with window buttons, activity bar, side bar with profiles and
  categories, editor tabs, status bar, with VS Code's codicons. The side bar and the editor are rounded cards on
  the window frame, as in current VS Code.
- Matched to VS Code from side-by-side captures: 43 px activity bar with a rounded square behind the active icon,
  cards with 6 px corners and a line drawn over their edge, 33 px tab strip with the first tab at the card's edge,
  breadcrumbs under the tabs, 12 px semi-bold side bar title and section headers, a 28 px status bar whose first
  icon sits under the activity bar, Windows' own window-button glyphs, and the search box centred with back and
  forward arrows (tab history). Side bar title buttons show on hover; a title bar button hides the side bar.
- Behaves like VS Code, checked by driving both apps side by side: the hand cursor on everything clickable,
  VS Code-style tooltips (500 ms, with a pointer), keyboard focus rings, a side bar resize handle (blue on hover,
  double-click resets), list scrollbars that show on hover, wheel scrolling without animation, a shadow under the
  breadcrumbs while the list is scrolled. Ctrl+B or clicking the active activity icon toggles the side bar.
- Behaves like a desktop app, not a web page: no browser right-click menu, no browser shortcuts (F5 reload, Ctrl+F,
  Ctrl+P, ...); right-clicking the title bar shows Windows' window menu; the window opens on the frame colour.
- Find in the mod list (Ctrl+F), VS Code's find box: slides in, highlights matches, Enter / Shift+Enter (F3) move
  between them, match case / whole word / regular expression (Alt+C / W / R), "show only matches" (Alt+L), resizable.
  It replaces the filter box; Launch moved to the tab strip and the enabled count to the status bar.
- Status bar and focus as VS Code's Modern UI (from its source and captures): items 3 px apart with 5 px inside, the
  ends 6 px, 12 px at the sides, 16 px icons, a pressed state; when the window loses focus the title bar and the frame
  dim (`#323233`, text `#69696a`) and the rest stays. Notifications get Modern UI's 8 px corners.
- The workspace: the folder Stroma.exe is in. Stroma creates `Stroma\Library\` (the games' setups) and
  `Stroma\System\` (settings, plugins, logs, this PC's details) next to it and nothing else; the log moves into
  `Stroma\System\Logs\`. A notice (VS Code-style, "Don't Show Again") says when Stroma.exe sits somewhere risky: a
  drive's root, Program Files, Windows, OneDrive / Dropbox, Desktop, Downloads, Temp, a network drive, a game folder.
- A game's setup in the core: mods with `Mod.toml`, profiles with `Load order.toml` (separators, enabled mods),
  create / copy / rename / delete profiles, new mod folders join the load order switched off, missing ones are
  reported, files are saved safely. Every file Stroma writes is commented for editing by hand.
- Games found through Steam (its library folders and app manifests, read by Stroma's own parser). "Add a Game…"
  (VS Code's quick pick) lists the installed games, Crimson Desert marked as supported; adding one creates its
  folder in `Stroma\Library\` and keeps where it is installed in `Stroma\System\This PC\`. With no game yet, a
  VS Code-style welcome page shows instead of the mod list.
- Mod list on the game's real data: groups from separators (fold open and closed), enable checkboxes, priority
  numbers, drag to reorder (a landing line and a label that follow the pointer, Escape cancels), and a "folder
  missing" note. Every change is saved at once to the profile's `Load order.toml`.
- Profiles in the side bar: switch, new (a copy of the current one, named in VS Code's input box), rename and delete
  (buttons on hover; the last profile can't be deleted). Errors from the core show as error notifications.
- Logging: one log for the core and the interface, in the console and in a rotating `stroma.log` in the app's log
  folder.
