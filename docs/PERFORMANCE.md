# Performance

How fast Stroma is, how that was measured, and what a change has to stay under. All numbers are from one PC: Core i9-14900K, 64 GB of memory,
Windows 11, a 165 Hz screen.

## From Play to the game's own program

Skyrim with a large list, in Stroma and in the list's own Mod Organizer 2, in turns. Measured is the time until Skyrim's program runs. Loading the
game takes far longer and comes after it.

|                                      | Stroma             | Mod Organizer 2     | Starts of each |
| ------------------------------------ | ------------------ | ------------------- | -------------- |
| The manager is open                  | 1.5 to 1.6 s       | 3.8 to 4.0 s        | 6              |
| The manager is closed                | 2.3 to 2.4 s       | 6.4 to 6.7 s        | 6              |
| Open, the list no longer in memory   | 2.0, 2.4 and 5.7 s | 5.2, 5.2 and 5.3 s  | 3              |
| Closed, the list no longer in memory | 3.6, 3.6 and 6.7 s | 7.3, 7.6 and 18.1 s | 3              |

- **The list:** Nordic Souls, installed with Wabbajack and imported into Stroma: 1,329 mods on, 1,055 plugins, 196,594 files.
- **Versions:** Stroma 0.66.0 with changes that aren't released yet, Mod Organizer 2 2.5.2, Skyrim 1.6.1170. December 30, 2026.
- **No longer in memory:** 80 GB of other files were read first, so Windows had dropped the mods' files. That is close to a restart, not quite the same.
- **Again:** `python tools/live/tour_list.py <the list's folder> <profile> 3 start`, with `cold=<a folder with much in it>` for the lower half.

In the game itself both ran as smoothly, tried with a smaller list. What the file system costs a program is in [VFS.md](VFS.md#performance).

## Stroma itself

What a release build stays under. `tools/perf/measure.py` checks it with a profile of 600 entries, and fails when a number is over.

|                                                       | Limit  | December 31, 2026 |
| ----------------------------------------------------- | ------ | ----------------- |
| Start, until the window shows with the mod list in it | 800 ms | 380 to 420 ms     |
| Memory after 5 seconds, WebView2 included             | 400 MB | 286 MB            |
| More memory in the page after three rounds of work    | 2 MB   | 0.2 MB            |
| More elements in the page after three rounds of work  | 0      | 0                 |
| The slowest frame while it works                      | 25 ms  | 9 ms              |

**The start depends on the drive that Stroma's own data is on**, which is Windows' own. Those numbers are from an SSD. With that data on a hard disk the same
start took 840 to 1,070 ms, as the page waits there for WebView2 to open its storage. A start with new WebView2 data, like the first one after an install, took
530 ms on the SSD and about 6 seconds on the hard disk.

At 165 Hz a frame lasts 6.1 ms. In three rounds of scrolling, menus, finding and dragging none came late enough to be seen.

## Measure it again

Before a release, and after work on the start, the lists or anything that moves:

```
npx tauri build --no-bundle
python tools/perf/measure.py
```

It needs Python with `psutil`, `pillow` and `websocket-client`. It takes about a minute, on a desktop nobody sees, with a library of its own on Windows' drive. The PC stays usable, but a busy one is slower: run it twice before you trust a bad
number. `python tools/perf/measure.py <Stroma.exe>` measures another build, and `--show` opens the same library on your screen.

- Every number is the middle one of several, so a single hitch doesn't count. The first start is only printed.
- Memory moves by tens of MB between runs, with WebView2's graphics process. Growth in the page is what shows a leak.
