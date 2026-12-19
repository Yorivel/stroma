# Third-party notices

Stroma's own code is not licensed for reuse. It includes or depends on the following open-source work:

- **Codicons** (`@vscode/codicons`), © Microsoft Corporation, icons under
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), code under MIT. https://github.com/microsoft/vscode-codicons
- **Tauri** (MIT / Apache-2.0), **Svelte** and **SvelteKit** (MIT), **Vite** (MIT): build and runtime frameworks.
- **notify** (CC0-1.0) and **notify-debouncer-mini** (MIT / Apache-2.0): watching Settings.toml for hand edits.
- **trash** (MIT): moving a deleted profile, or a mod being replaced, to the Recycle Bin.
- **zip** (MIT) and **sevenz-rust2** (Apache-2.0): unpacking mods from zip and 7z archives.
- **7-Zip** (© Igor Pavlov; GNU LGPL, with the unRAR licence restriction for its RAR code): not shipped with Stroma.
  Stroma downloads 7-Zip's own release and keeps `7z.exe`, `7z.dll` and 7-Zip's `License.txt` together in
  `%APPDATA%\Stroma\Tools\7-Zip\`, to unpack rar archives. https://www.7-zip.org
- **minisign-verify** (MIT) and **futures-util** (MIT / Apache-2.0): checking an update's signature, streaming its
  download.
- **oozextract** (MIT): unpacking the lists of file names in Cyberpunk 2077's archives.
- **roxmltree** (MIT / Apache-2.0): reading FOMOD installers.
- **MinHook** (© Tsuda Kageyu, BSD-2-Clause), compiled into `StromaVFS.dll` through the **minhook** crate (MIT):
  hooking the game's file calls. https://github.com/TsudaKageyu/minhook
- **Log File Highlighter** (`emilast/vscode-logfile-highlighter`, MIT, © Emil Åström), the grammar VS Code ships for
  its `log` language (`extensions/log/syntaxes/log.tmLanguage.json`): `src/lib/logsyntax.ts` is a port of its patterns.

The interface is rebuilt from Visual Studio Code 1.146 (Code - OSS, MIT licence, © Microsoft Corporation): the
Dark+ theme's colours and the CSS rules, sizes and behaviour of its workbench and Modern UI, each credited where it
is used (see docs/VSCODE-PARITY.md for every source file). Code ported from it: `src/lib/filters.ts` (from
`src/vs/base/common/filters.ts` and `strings.ts`). Its MIT notice applies to what is taken from it:

> Copyright (c) 2015 - present Microsoft Corporation. Permission is hereby granted, free of charge, to any person
> obtaining a copy of this software ... (the MIT License, full text at https://github.com/microsoft/vscode/blob/main/LICENSE.txt).

"Visual Studio Code" and "VS Code" are Microsoft's trademarks; Stroma is not affiliated with or endorsed by Microsoft.
