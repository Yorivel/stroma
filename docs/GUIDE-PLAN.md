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
- Pictures are placeholders until the real ones are taken: `docs/GUIDE-MEDIA.md` lists each one.

## Pages

| Section         | Page                         | What it answers                                                         | State   |
| --------------- | ---------------------------- | ----------------------------------------------------------------------- | ------- |
| Start here      | Home                         | What Stroma is, which games                                             | drafted |
|                 | Quick Setup                  | From the download to the first mod                                      | drafted |
|                 | Coming from MO2 or Vortex    | What is called what, what is different                                  |         |
|                 | How Stroma works             | Why the game's files stay as they are                                   |         |
| Mods            | Install mods                 | Nexus, archives, installers with options, a chosen place in the list    |         |
|                 | Fix a mod Stroma can't place | Choose Files, Fix Files, use as game folder                             |         |
|                 | The mod list                 | On and off, order, separators, flags, find and filter, undo             |         |
|                 | Conflicts                    | Who wins, turning it round, ignoring one                                |         |
|                 | A mod's window               | Files, text files, notes; your own changes and updates                  |         |
|                 | Update mods                  | Updates, another version, what happens to your changes                  |         |
|                 | Delete and clean up          | The Recycle Bin, Clean Up Unused Mods                                   |         |
| Nexus Mods      | Account and downloads        | Free and Premium, download links, pause and resume                      |         |
|                 | Browse, track and endorse    | The Nexus Mods tab                                                      |         |
|                 | Collections                  | Installing one, what is optional                                        |         |
| Play            | Start the game               | Launch, the lock, vanilla, when the mods didn't come in                 |         |
|                 | Start it outside Stroma      | Steam and shortcuts, online games                                       |         |
|                 | Profiles, saves and settings | Several setups, saves of their own                                      |         |
|                 | After a game update          | What to check first                                                     |         |
|                 | Tools                        | Programs that see the mods, where they write                            |         |
| Your games      | One page per game            | Crimson Desert, Cyberpunk 2077, The Witcher; Skyrim once it is released |         |
| Your setup      | Libraries and storage        | Where mods live, moving, backing up, another PC                         |         |
|                 | The window                   | Views, commands, shortcuts, themes                                      |         |
|                 | Settings                     | Every setting                                                           |         |
|                 | Update and uninstall Stroma  | What stays                                                              |         |
| When it's wrong | Problems and answers         | By what is seen                                                         |         |
|                 | Report a problem             | What to send, what to leave out                                         |         |

## To try in the real app

- Quick Setup from start to end on a clean Windows user: the installer's boxes, the sign-in, the first check, the first launch.

## For the user

- A GitBook space connected to this repository (Git Sync, branch `main`), once the guide is merged.
- Until Nexus Mods gives Stroma its own sign-in (#32), Quick Setup explains the API key; it changes with that.

## The Nexus Mods page

`docs/nexus-page.bbcode` is its new text, for the release that brings the UX update and Skyrim. It uses the pictures of
`docs/GUIDE-MEDIA.md`. **Not before that release, and only at the user's word:** the page loads its pictures from the
`nexus` branch, so what is pushed there is public at once.

1. Take the pictures, and check every line of the text against the released build.
2. On the `nexus` branch: the text into `description.bbcode`, The Witcher and Skyrim into `summary.txt`, the pictures into
   `media/`, the numbered old ones out only after the new text is on the page.
3. `publish.py`, then look at the page.
