# Roadmap

Where Stroma stands, what comes next, and the decisions it is built on. The tasks themselves are the
[issues](https://github.com/Yorivel/stroma/issues), what users got is in the [changelog](../CHANGELOG.md), and what is being worked on right now is
on top of the [development log](log.md).

## Where it stands

Stroma runs six games from Steam with mods: Crimson Desert, Cyberpunk 2077, Hogwarts Legacy, Skyrim Special Edition, The Witcher and The Witcher 3.
Mod lists, installing, conflicts, profiles, saves, tools, Nexus Mods' downloads, updates and collections, backups, and bringing a setup over from Mod
Organizer 2 or Vortex are built.

It is still a test version, and 0.x says so: it changes often, and people should keep a backup of their mods and saves.

The milestones named in the code's comments: M1 the mod list, M2 installing, M3 running Crimson Desert, M4 conflicts, M5 Nexus Mods, M6 saves and game
updates. All are built. Of M7, games from outside Stroma, only the first step is ([#12](https://github.com/Yorivel/stroma/issues/12)).

## Before the official release

- **Nexus Mods' own sign-in** ([#32](https://github.com/Yorivel/stroma/issues/32)). Nexus Mods has to register Stroma for it first. Until then a
  Personal API Key stands in, which is only meant for test versions and goes with the sign-in.
- **Every game, every way to start it, for hours** ([#126](https://github.com/Yorivel/stroma/issues/126)), and Skyrim with very large lists
  ([#116](https://github.com/Yorivel/stroma/issues/116)).
- **Other stores than Steam,** or after it: not decided ([#162](https://github.com/Yorivel/stroma/issues/162)). Nothing is built for them yet.

## Planned

In no fixed order:

- **What a session changed, in one place** ([#45](https://github.com/Yorivel/stroma/issues/45)): what the game and its tools wrote or deleted, to
  keep, move into a mod or undo.
- **Lists stay as their author made them** ([#147](https://github.com/Yorivel/stroma/issues/147)) until you edit or copy them: collections, and lists
  that Wabbajack installed ([#63](https://github.com/Yorivel/stroma/issues/63)).
- **Offline Mode** ([#68](https://github.com/Yorivel/stroma/issues/68)) for single-player games with an online part.
- **ReShade in every game** ([#80](https://github.com/Yorivel/stroma/issues/80)), with its presets in the profile.
- **Reporting a problem from Stroma** ([#69](https://github.com/Yorivel/stroma/issues/69)), with everything a report needs and nothing private.
- **The guide on a site of its own** ([#73](https://github.com/Yorivel/stroma/issues/73)). It is in this repository and in the program already.
- **Games from outside Stroma** ([#12](https://github.com/Yorivel/stroma/issues/12)): see [The core knows no game](#the-core-knows-no-game).

Later, perhaps: CurseForge ([#115](https://github.com/Yorivel/stroma/issues/115)), a change format of Stroma's own for Crimson Desert
([#112](https://github.com/Yorivel/stroma/issues/112)), and scripts for a game's support.

On hold: syncing PCs ([#76](https://github.com/Yorivel/stroma/issues/76)), sharing a mod list ([#118](https://github.com/Yorivel/stroma/issues/118)),
and settling The Witcher 3's script clashes by hand ([#122](https://github.com/Yorivel/stroma/issues/122)).

## Decisions

None of these is final. Before a part is changed, the decisions about it are looked at again, and changed here when they no longer hold.

### The game folder is never written

Decided 2026-12-13. Mods reach a game through Stroma's own file system ([VFS.md](VFS.md)). No mod is copied, moved or linked into the game's folder, and
what the game writes goes to `Game Output\`. So the game can be played without mods at any time, an update finds the game's own files, and a crash
leaves nothing to repair.

The one exception is Stroma's own: the folder DLL and the note beside it, two small files through which a game loads its mods however it is started
([#44](https://github.com/Yorivel/stroma/issues/44)). They are recorded and come out again. Anything else in that folder changes only when the user asks for it:
**Clean Up**, **Take Vortex's Mods Out**, or moving a mod that lies there.

### The core knows no game

Decided 2026-12-14. Libraries, profiles, installing and the file system are the same for every game. What only one game needs is in its plugin: where files
go, what is merged, who wins, how it is started. Crimson Desert was the first, because a demanding game shows whether that line holds.

A game whose mods are plain files needs a text file ([ADD-A-GAME.md](ADD-A-GAME.md)), any other one a bit of code. Both are built into Stroma for now. The plan
is that Stroma offers a game's plugin when it finds the game, as VS Code offers an extension for a file it knows, and that others can write them. Still
open: where they are listed, how they earn trust, since they bring code into games, and what they are written in. WebAssembly is the favourite, as it
can only do what Stroma lets it.

### One app per PC, libraries for the mods

Decided 2026-12-13 ([#36](https://github.com/Yorivel/stroma/issues/36)). Before, every setup was a Stroma of its own, and people ended up with several. Now it works
as Steam does with its library folders: one program, and a library on each drive that has games.

- **A library has only what belongs to the games:** mods, profiles, load orders, downloads. Nothing about the PC or its user, no full paths, no sign-in.
  Copied to another PC and added there, it works.
- **It is known by its id and its drive's,** so a new drive letter doesn't lose it.
- **One for each drive,** `StromaLibrary` at its root, made when a game there needs it. A folder of one's own works too.
- **One Stroma for each game:** a lock in the game's folder names the one that has it open. It is gone when that Stroma is, also after a crash, so
  nothing has to be taken over by force.

### A changed game folder is asked about, not refused

Changed 2026-12-25: before, Stroma refused to start such a game. It compares the folder with Steam's own record of the installed version
([#41](https://github.com/Yorivel/stroma/issues/41)). The first launch asks, **Play Anyway** or **Clean Up**; after that only what is new is told. What Clean Up
moves out are Found Files and can be put back; only what **Back Up...** makes is called a backup.

### Other managers' setups are left alone

Decided 2026-12-25. An import reads a setup of Mod Organizer 2 or Vortex and copies it. Moving the mods over, or sharing them to try Stroma out, happens
only when the user picks that ([#132](https://github.com/Yorivel/stroma/issues/132)), and there is a way back.

### Installed and updated like VS Code

Decided 2026-12-13 ([#27](https://github.com/Yorivel/stroma/issues/27)). `StromaSetup.exe` installs for one user, without admin rights. Updates come in the
background, are checked against Stroma's key and wait for **Restart to Update**. Uninstalling takes the program; settings and libraries only when asked.

### Nexus Mods through its own sign-in

A Personal API Key was ruled out at first and allowed for the time being on 2026-12-12, as Nexus Mods looks at an app before it registers it. The key is
checked with Nexus Mods, kept in Windows' credential store, and never shown or logged. Nexus Mods' links are taken over only when the user says so, and
given back to the program that had them.

### Own code only

Nothing is copied from other mod managers or game tools. What Stroma knows of a game comes from the game itself, its mods and public descriptions. Open-source libraries are welcome, with their licences in [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md). The file system is Stroma's own
too; [VFS.md](VFS.md) says why.

### Name and licence

Stroma is Greek for a layer. Until 2026-11-14 it was called Strata, too close to Stratum, another mod manager. The licence is MPL-2.0 (2026-12-19): Stroma's own
files stay open, and a plugin may have any licence.
