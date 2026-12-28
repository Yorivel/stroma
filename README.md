<div align="center">

<img src="assets/readme-top.png" alt="Warning: Stroma is under heavy development, not fully tested yet and not ready to be your main mod manager. Below it, the banner: Stroma Mod Manager, mods layered over the game, never copied into it">

</div>

<details>
<summary><b>Why Stroma isn't ready to be your main mod manager</b></summary>
<br>

**Stroma is under heavy development and not fully tested yet. Please don't use it as your main mod manager.**

- **It isn't tried enough yet.** Long sessions, very large mod lists and many combinations of mods and tools are still being
  tested, and some games have had far less testing than others.
- **Faults can still touch your files.** Up to 0.64, for example, some modding tools could write into the real game folder
  through Stroma. That is fixed, but there can be more like it.
- **It changes quickly.** New versions come often, sometimes several a day. Each can bring new faults or change how something
  works.
- **The Nexus Mods sign-in is temporary.** The Personal API Key is only there while Stroma is being tested. Once Nexus Mods has
  registered Stroma, you sign in on their site in your browser instead.

Want to try it anyway? Keep the mod manager you have, back up your mods and saves first, and
[report what goes wrong](https://github.com/Yorivel/stroma/issues).

</details>

<div align="center">

**A mod manager for PC games that looks and works like VS Code.**<br>
Your mods stay in their own folders and are layered over the game while it runs, so its own files are never replaced.

[![Download for Windows 11](assets/button-download.svg)](https://github.com/Yorivel/stroma/releases/latest) &nbsp;
[![Donate with PayPal](assets/button-donate.svg)](https://paypal.me/Strahlimeier)

[Guide](guide/README.md) &nbsp;·&nbsp;
[What's new](CHANGELOG.md) &nbsp;·&nbsp;
[Report a bug or an idea](https://github.com/Yorivel/stroma/issues/new/choose)

[![Checks](https://github.com/Yorivel/stroma/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Yorivel/stroma/actions/workflows/ci.yml)
[![CodeQL](https://github.com/Yorivel/stroma/actions/workflows/github-code-scanning/codeql/badge.svg?branch=main)](https://github.com/Yorivel/stroma/actions/workflows/github-code-scanning/codeql)
[![Secret scanning: on](assets/badge-secrets.svg)](https://github.com/Yorivel/stroma/security)
[![Dependabot: on](assets/badge-dependabot.svg)](https://github.com/Yorivel/stroma/security)
[![Security problem? Report it privately](assets/badge-report.svg)](https://github.com/Yorivel/stroma/security/advisories/new)

</div>

![A profile's mod list, with separators, conflicts and updates](guide/.gitbook/assets/mod-list.png)

## Why Stroma

- **Your game's own files are never replaced.** Turn a mod off and the next start is without it. Nothing to clean up.
- **Files beside the game's exe work like any other mod.** Script extenders and ReShade need no extra plugin.
- **Conflicts you can see.** Who wins and who loses, file by file, also inside `.bsa` and `.archive` files.
- **Bring your setup along** from Mod Organizer 2 or Vortex. The other manager's files stay as they are.
- **Built around Nexus Mods:** downloads, updates, requirements and collections.
- **Hard to break.** `Ctrl+Z` undoes changes to your mod list, and deleted mods go to the Recycle Bin.

## Games

![The games Stroma starts with mods: Crimson Desert, Cyberpunk 2077, The Witcher, The Witcher 3, Skyrim Special Edition and Hogwarts Legacy](guide/.gitbook/assets/supported-games.png)

**Your game isn't here?** Stroma can already install and organise mods for any Steam game.
[Ask for it](https://github.com/Yorivel/stroma/issues/new?template=game.yml) to be started with them too, or [add it yourself](#add-a-game-or-help-out).

## A closer look

<table>
  <tr>
    <td width="50%"><img src="guide/.gitbook/assets/home.png" alt="Home, with four games as covers"><br><b>Home.</b> All your games, their profiles and updates.</td>
    <td width="50%"><img src="guide/.gitbook/assets/conflicts.png" alt="The Conflicts view beside the mod list"><br><b>Conflicts.</b> What each mod wins and loses, and to which one.</td>
  </tr>
  <tr>
    <td><img src="guide/.gitbook/assets/plugins.png" alt="Skyrim's Plugins view, with a plugin whose master is missing"><br><b>Plugins.</b> Skyrim's load order, and what is wrong with it.</td>
    <td><img src="guide/.gitbook/assets/downloads.png" alt="The Downloads view with a mod's page open"><br><b>Downloads.</b> Your archives, with their Nexus Mods page beside them.</td>
  </tr>
  <tr>
    <td><img src="guide/.gitbook/assets/order.gif" alt="Several mods dragged under a separator, then undone"><br><b>Your order.</b> Drag several mods at once, and undo it.</td>
    <td><img src="guide/.gitbook/assets/themes.gif" alt="Four colour themes one after the other"><br><b>Your look.</b> Themes, and views you can move around.</td>
  </tr>
</table>

## Get started

1. Download `StromaSetup.exe` from the [latest release](https://github.com/Yorivel/stroma/releases/latest) and run it. You need 64-bit Windows 11 and a game installed through Steam.
2. Add your game on Home.
3. Get a mod, or bring your setup from Mod Organizer 2 or Vortex, and press **Launch**.

[Quick Setup](guide/start/quick-setup.md) goes through it step by step.

> [!WARNING]
> Online modes can ban modded games. Choose **Play Vanilla** before you play online.

## Add a game, or help out

- **A game:** one whose mods are files for its own folder needs a single text file and no code. The steps are in [Adding a game](src-tauri/plugins/crimson-desert/README.md#adding-a-game). Send it as a pull request, and everyone gets it.
- **A bug:** [report it](https://github.com/Yorivel/stroma/issues/new?template=bug.yml), or send a fix.
- **A feature:** please [open an issue](https://github.com/Yorivel/stroma/issues/new?template=idea.yml) before you build it.

Never include game files, anything taken out of them, or other people's mods.

<details>
<summary><b>Build it yourself</b></summary>
<br>

Stroma's core is Rust (Tauri 2), its interface Svelte 5 and TypeScript. You need Rust (stable), Node.js 22.17 or newer and
the WebView2 runtime (part of Windows 11).

```
npm install
npm run tauri dev      # run with hot reload
npm run tauri build    # release build + installer
npm run format         # format everything
npm run lint           # all checks (formatting, types, clippy)
python scripts/make_icons.py   # rebuild the app icons from assets/logo*.svg
cargo test --manifest-path src-tauri/Cargo.toml
```

- How the code is organised: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- The rules it follows (commits, comments, logging): [CONTRIBUTING.md](CONTRIBUTING.md)
- Logs: `%APPDATA%\Stroma\Logs\stroma.log`

</details>

## Support Stroma

Stroma is free and stays free, and a donation doesn't change that: nothing is locked behind one. If it saves you some time and you'd like to give something back:

[![Donate with PayPal](assets/button-donate.svg)](https://paypal.me/Strahlimeier)

## Licence

[Mozilla Public License 2.0](LICENSE): Stroma's own files stay open when changed and shared, while game plugins and other work
built on it may use any licence. Third-party work it includes or fetches is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Stroma isn't affiliated with the makers of these games, Nexus Mods or Microsoft.
