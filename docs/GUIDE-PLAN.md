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

All of `guide/SUMMARY.md` is written, from the code of the version that brings the UX update, the import and Skyrim. None of it
has been followed step by step in the real app yet. Skyrim's page is written from `feat/skyrim`: check it again once that is merged.

## To try in the real app

- Quick Setup from start to end on a clean Windows user: the installer's boxes, the sign-in, the first check, the first launch.
- On a throwaway modded setup: the import from Mod Organizer 2 and Vortex, each choice of Clean Up, Put Back, Play Anyway.
- Profiles' own saves on and off, the notice of a start from Steam, a backup and its import, the uninstaller's questions.
- Skyrim: SKSE, the Plugins view's fixes, LOOT with Undo.

## For the user

- A GitBook space connected to this repository (Git Sync, branch `main`), once the guide is merged.
- Until Nexus Mods gives Stroma its own sign-in (#32), Quick Setup explains the API key; it changes with that.
- Known Issues (`guide/help/known-issues.md`): a fixed one goes out in the commit that fixes it. The warning about 0.50.0 stays while people may still have it.

## The Nexus Mods page

`docs/nexus-page.bbcode` is its new text, for the release that brings the UX update and Skyrim. It uses the pictures of
`docs/GUIDE-MEDIA.md`. **Not before that release, and only at the user's word:** the page loads its pictures from the
`nexus` branch, so what is pushed there is public at once.

1. Take the pictures, and check every line of the text against the released build. Once the guide is public, add its link at the top.
2. On the `nexus` branch: the text into `description.bbcode`, The Witcher and Skyrim into `summary.txt`, the pictures into
   `media/`, the numbered old ones out only after the new text is on the page.
3. `publish.py`, then look at the page.
