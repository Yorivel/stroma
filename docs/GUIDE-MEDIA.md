# The pictures

Every picture of Stroma in the guide, in the README and on the Nexus Mods page is taken by a script: the real program with real mods, on a desktop
nobody sees. After a change to the interface, one command takes them all again, so none has to be older than the release it is shown with.

## Take them

```
python tools/media/guide_pictures.py <Stroma.exe> <mods folder> <Skyrim's folder>
python tools/media/page_pictures.py <Stroma.exe> <mods folder> <Skyrim's folder>
```

The first takes the guide's and the README's, the second the Nexus Mods page's. Both use the mods named in `tools/media/real_app.py`. With names behind
it, `guide_pictures.py` takes only those: `... mod-list order`.

- **They need** Python with `pillow`, `psutil` and `websocket-client`; the `mods` folder of a Mod Organizer 2 setup that has these mods and their downloads
  (the list Nordic Souls has them); Skyrim's folder, which is only read; the covers that Steam keeps on this PC; and a Stroma that is signed in to Nexus Mods,
  with Premium for `reshade`, whose mods it downloads.
- **It takes** about five minutes for all of them. The first run copies some 6,000 small files as well.
- **The guide's** land in `testing/runs/guide/pictures`. Look at each one, then put it into `guide/.gitbook/assets`. `src/lib/guide.test.ts` says when a page
  names one that isn't there.
- **The README's** are seven of the same, taken with the released build, in `assets/app`. So they stay as they are when the guide on `main` moves on.
- **The Nexus Mods page's** go straight into `docs/nexus`. Look at them too, then run `nexus_page.py` ([RULES.md](RULES.md), "The Nexus Mods page").

## Rules

- **Real mods, and what they really do.** Stroma works out by itself who wins, what has an update and what is missing. Nothing is drawn in but the
  films' mouse pointer.
- **Nothing private:** no account name or picture, no key, no folder with the Windows user's name (so never the Output view's lines), and nothing that
  Nexus Mods marks as adult content.
- **One look:** Dark+, a window of 1020 x 600 taken at twice its size, saved as WebP. A film is a WebP too. It ends as it began where it can, and stays
  under 600 KB, as the guide is in the download.
- **True colors:** a capture comes in the screen's own, and `true_colours` in `real_app.py` turns it into what everybody sees. Right when the top of
  Stroma's logo is 31, 156, 240 in the saved file.
- **A new picture is a scene in the script,** not taken by hand. Each scene opens the window anew in the same state, so none depends on another.

## What each one shows

| Picture            | Shows                                                                                   | Used by                                 |
| ------------------ | --------------------------------------------------------------------------------------- | --------------------------------------- |
| `mod-list`         | Skyrim with its mods in groups, who wins, and what has an update                        | Guide: first page, The Mod List. README |
| `order` (film)     | Three mods picked, dragged into another group, and back with `Ctrl+Z`                   | Guide: The Mod List. README             |
| `views` (film)     | The same list with pictures, as tiles, and as plain rows                                | Guide: The Mod List                     |
| `conflicts`        | Skyland clicked in the list, beside the Conflicts view: those it wins over and loses to | Guide: Conflicts. README                |
| `compare`          | Two mods' `po3_MoonMod.ini` side by side                                                | Guide: Conflicts                        |
| `installer`        | Immersive Sounds - Compendium asks which bow sounds to put in                           | Guide: Install Mods                     |
| `mod-window`       | TrueHUD's page on **Files**, with a file that was changed and one that was added        | Guide: A Mod's Page                     |
| `text-files`       | Its settings file, open in a tab                                                        | Guide: A Mod's Page                     |
| `tools`            | SSEEdit, DynDOLOD and BodySlide, and what a tool's menu has                             | Guide: Tools                            |
| `plugins`          | `BSHeartland.esm`, whose master is in a mod that is off, and the menu that turns it on  | Guide: Skyrim's Plugins. README         |
| `downloads`        | Every download with its picture, two of them to install                                 | Guide: Account & Downloads. README      |
| `nexus-mods`       | A search in Skyrim's mods on Nexus Mods                                                 | Guide: Browse, Track & Endorse          |
| `collections`      | A collection's page with its mods                                                       | Guide: Collections                      |
| `first-start`      | The card of the first start, with five games found                                      | Guide: Quick Setup                      |
| `compare-profiles` | Two profiles side by side, with what differs                                            | Guide: Profiles, Saves & Settings       |
| `split` (film)     | A tab dragged to the right edge                                                         | Guide: The Window                       |
| `layout` (film)    | A mod's page dragged from the right to the left                                         | Guide: The Window                       |
| `themes` (film)    | Stroma's four themes, one after the other                                               | Guide: The Window. README               |
| `theme-designer`   | The colors of a theme of one's own                                                      | Guide: Your Own Theme                   |
| `reshade`          | ReShade's tab with the presets of three mods                                            | Guide: ReShade                          |
| `home`             | The games as covers, one of them with the plug for mods outside Stroma                  | README                                  |

Made by other scripts: `supported-games.webp` (`tools/media/supported_games.py`), the README's film and the card for shared links
(`tools/media/readme_art.py`), and the Nexus Mods page's artwork (`docs/nexus/art.html`).

## Not taken yet

These need the real screen or a running game. With the picture, its line goes into the page:

| Picture              | Would show                                                                           | For                                |
| -------------------- | ------------------------------------------------------------------------------------ | ---------------------------------- |
| `install-from-nexus` | **Mod Manager Download** in the browser, the download in Stroma, the mod in the list | Guide: Quick Setup                 |
| `drop-archive`       | A `.zip` dragged from Windows between two mods                                       | Guide: Install Mods                |
| `files-from-windows` | A file dragged from Windows into a folder on a mod's page                            | Guide: A Mod's Page                |
| `running`            | The card while the game runs: the profile's name and what loaded                     | Guide: Quick Setup, Start the Game |
| `outside-start`      | The notice in the corner after a start from Steam                                    | Guide: Start It Outside Stroma     |
