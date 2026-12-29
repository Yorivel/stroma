> [!WARNING]
> **Stroma is under heavy development and not fully tested yet. Please don't use it as your main mod manager.**
>
> - **It isn't tried enough yet.** Long sessions, very large mod lists and many combinations of mods and tools are still being
>   tested, and some games have had far less testing than others.
> - **Faults can still touch your files.** Up to 0.64, for example, some modding tools could write into the real game folder
>   through Stroma. That is fixed, but there can be more like it.
> - **It changes quickly.** New versions come often, sometimes several a day. Each can bring new faults or change how something
>   works.
> - **The Nexus Mods sign-in is temporary.** The Personal API Key is only there while Stroma is being tested. Once Nexus Mods has
>   registered Stroma, you sign in on their site in your browser instead.
>
> Want to try it anyway? Keep the mod manager you have, back up your mods and saves first, and
> [report what goes wrong](https://github.com/Yorivel/stroma/issues).

<div align="center">

<img src="https://raw.githubusercontent.com/Yorivel/stroma/nexus/media/banner.png" alt="Stroma Mod Manager: mods layered over the game, never copied into it">

**A mod manager for PC games that looks and works like VS Code.**<br>
Your mods stay in their own folders and are layered over the game while it runs, so its own files are never replaced.

[![Download for Windows 11](assets/button-download.svg)](https://github.com/Yorivel/stroma/releases/latest/download/StromaSetup.exe) &nbsp;
[![Donate with PayPal](assets/button-donate.svg)](https://paypal.me/Strahlimeier)

[Guide](guide/README.md) &nbsp;·&nbsp;
[What's new](CHANGELOG.md) &nbsp;·&nbsp;
[All versions](guide/help/versions.md) &nbsp;·&nbsp;
[Report a bug or an idea](https://github.com/Yorivel/stroma/issues/new/choose)

[![Checks](https://github.com/Yorivel/stroma/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Yorivel/stroma/actions/workflows/ci.yml)
[![Release build](https://github.com/Yorivel/stroma/actions/workflows/release.yml/badge.svg?event=push)](https://github.com/Yorivel/stroma/actions/workflows/release.yml)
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

1. Download [StromaSetup.exe](https://github.com/Yorivel/stroma/releases/latest/download/StromaSetup.exe) and run it. You need 64-bit Windows 11 and a game installed through Steam.
2. Add your game on Home.
3. Get a mod, or bring your setup from Mod Organizer 2 or Vortex, and press **Launch**.

[Quick Setup](guide/start/quick-setup.md) goes through it step by step.

> [!WARNING]
> Online modes can ban modded games. Choose **Play Without Mods** before you play online.

### Is it the real Stroma?

- **Download it only here,** from this repository's [Releases](https://github.com/Yorivel/stroma/releases). Copies on other sites, under videos or in chats aren't from us and may have been changed.
- **It's free.** If somebody sells Stroma, or a "premium" or "unlocked" version, it isn't ours.
- **It never asks for your Nexus Mods or Steam password,** and you never have to turn off your antivirus for it. If your antivirus reports something, stop and [tell us](https://github.com/Yorivel/stroma/issues).
- **Windows may say "unknown publisher",** as Stroma has no paid code signing certificate yet. Check where your file came from before you go on.
- **You can check it yourself.** From 0.66.0 on, GitHub builds each release from the public code and signs a record of it. With [GitHub's command line](https://cli.github.com): `gh attestation verify StromaSetup.exe --repo Yorivel/stroma`

## Add a game, or help out

- **A game:** one whose mods are files for its own folder needs a text file and one line of code: [Adding a game](docs/ADD-A-GAME.md). Send it as a pull request, and everyone gets it.
- **A bug:** [report it](https://github.com/Yorivel/stroma/issues/new?template=bug.yml), or send a fix.
- **A feature:** please [open an issue](https://github.com/Yorivel/stroma/issues/new?template=idea.yml) before you build it.

Never include game files, anything taken out of them, or other people's mods.

<details>
<summary><b>Build it yourself</b></summary>
<br>

Stroma's core is Rust (Tauri 2), its interface Svelte 5 and TypeScript. You need [Rust](https://rustup.rs) with the C++ build tools and
[Node.js](https://nodejs.org) 22.17 or newer.

```
npm ci
npm run tauri dev                        # run it, with hot reload
npm run tauri build -- --no-bundle       # src-tauri/target/release/Stroma.exe
```

`StromaSetup.exe`, the installer, is made by `python tools/release/release.py --build-only` with
[Inno Setup 6](https://jrsoftware.org/isinfo.php) and Python's Pillow.

How to send a change: [CONTRIBUTING.md](CONTRIBUTING.md). How the code is organised: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

</details>

## Support Stroma

Stroma is free and stays free, and a donation doesn't change that: nothing is locked behind one. If it saves you some time and you'd like to give something back:

[![Donate with PayPal](assets/button-donate.svg)](https://paypal.me/Strahlimeier)

## Licence

[Mozilla Public License 2.0](LICENSE): Stroma's own files stay open when changed and shared, while game plugins and other work
built on it may use any licence. Third-party work it includes or fetches is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Stroma isn't affiliated with the makers of these games, Nexus Mods or Microsoft.
