# Performance

What Stroma keeps under (issue #26), how it is measured, and what was measured. The numbers are checked by
`tools/perf/measure.py` on a release build; run it before a release and after work that touches start-up, the mod list
or anything that animates:

```
npx tauri build --no-bundle
python tools/perf/measure.py
```

`python tools/perf/measure.py --show` opens the release build on that workspace to look at by hand.

It starts `src-tauri/target/release/stroma.exe` with its own WebView2 data folder and a DevTools port, in a workspace
next to it with a 600-entry profile (30 separators, 570 mods), and drives it through DevTools only (the PC stays
usable). It exits with an error when a number is over budget. It needs a desktop, so it is not part of CI.

## Budget

| What                                                         | Budget | Measured 2026-11-15 |
| ------------------------------------------------------------ | ------ | ------------------- |
| Start: process to window shown                               | 100 ms | 23 ms               |
| Start: process to the mod list on screen (600 entries)       | 800 ms | 545 ms              |
| Memory: Stroma + WebView2, idle (private bytes)              | 400 MB | 233–316 MB          |
| Memory: JavaScript heap growth over three rounds of the work | 2 MB   | none                |
| Memory: element growth over three rounds of the work         | 0      | 0                   |
| Frames: the slowest in any scenario (median of three runs)   | 25 ms  | 18 ms               |

Memory moves by tens of MB between runs with WebView2's graphics process; the heap and element counts are what show
a leak.

## Frames, by scenario (165 Hz: a frame every 6.1 ms)

| Scenario                           | Slowest | Late frames |
| ---------------------------------- | ------- | ----------- |
| Scroll the 600-entry list          | 6.2 ms  | 0           |
| Open and close the command palette | 6.2 ms  | 0           |
| Walk the menus with the keyboard   | 6.2 ms  | 0           |
| Type in the find box (600 entries) | 18.2 ms | 2           |
| Drag the command palette           | 6.2 ms  | 0           |

Late frames are counted, not budgeted: these numbers were taken while the list kept all its rows in the page, so
each letter typed in find re-drew the highlights of every matching row. The list is virtual now (#31: only the rows in
view and 10 either side are in the page); the find row is to be measured again on the real screen, and then late
frames get a budget too.

## How to read a slow result

- A one-off slow frame (a garbage collection, the first use of the frosted glass) is why each scenario runs three
  times and the median counts.
- The first launch after a build is cold (files not cached yet): its time is printed but not budgeted.
- Frame times come from `requestAnimationFrame` inside the page; the window may be behind others (the DevTools
  flags keep it rendering), so a busy PC can still slow it: run it twice before trusting a failure.
