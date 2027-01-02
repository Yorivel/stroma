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

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/layers-light.svg">
  <img src="assets/layers-dark.svg" alt="Stroma Mod Manager. Its logo opens into three layers: your game, whose own files are never replaced, your mods, and on top what you play, both as one while the game runs. Untick a mod, and only the two upper layers change.">
</picture>

**A free mod manager for PC games that looks and works like VS Code.**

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

![A Skyrim profile in Stroma: its mods in groups, with marks for who wins](assets/app/mod-list.webp)

## Why Stroma

- **See who wins before you play.** Click a mod: green ones win over it, red ones lose to it, also inside `.bsa` and `.archive` files. Not how you want it? Drag it somewhere else, or let one mod win a single file.
- **Untick a mod and it's out.** The game's own file is back, because it never left.
- **Start the game as you always do.** From Stroma, from Steam or from your desktop: your mods are there.
- **Skyrim was updated. Now what?** Before it starts, Stroma says which mods don't fit the new version, and why.
- **Which mod breaks my game?** Stroma [finds it with you](guide/help/faulty-mod.md): about 7 starts for 40 mods.
- **Old save, other mods?** Your newest saves are [copied](guide/play/profiles.md) before you play them with other mods.
- **SKSE, ReShade and whatever else goes beside the game's exe** install like any mod. No extra plugin needed.
- **Nexus Mods is built in:** downloads, updates, requirements and collections.
- **Bring your setup along** from Mod Organizer 2 or Vortex. [The old one stays as it is](guide/start/coming-from.md).

## Six games, each one learned by heart

Skyrim wants its plugins in order, The Witcher 3 its scripts merged, and Cyberpunk 2077 hides conflicts in packed files. Stroma learns a game's ways first. That's why there are six, and not sixty.

![The covers of Skyrim Special Edition, Cyberpunk 2077, The Witcher 3, Crimson Desert, Hogwarts Legacy and The Witcher](guide/.gitbook/assets/supported-games.webp)

What it does for each one: [Skyrim Special Edition](guide/games/skyrim/README.md), [Cyberpunk 2077](guide/games/cyberpunk-2077/README.md), [The Witcher 3](guide/games/the-witcher-3/README.md), [Crimson Desert](guide/games/crimson-desert/README.md), [Hogwarts Legacy](guide/games/hogwarts-legacy/README.md), [The Witcher](guide/games/the-witcher/README.md).

**Your game isn't here?** Stroma can already install and organize mods for any Steam game.
[Ask for it](https://github.com/Yorivel/stroma/issues/new?template=game.yml) to be started with them too, or [add it yourself](#add-a-game-or-help-out).

## A closer look

<table>
  <tr>
    <td width="50%"><img src="assets/app/home.webp" alt="Home: each game with its artwork, its profile and how many of its mods are on"><br><b>Home.</b> All your games, their profiles and updates.</td>
    <td width="50%"><img src="assets/app/conflicts.webp" alt="A mod is clicked: in the list, those it loses to are green and those it wins over red, beside the Conflicts view"><br><b>Conflicts.</b> What each mod wins and loses, and to which one.</td>
  </tr>
  <tr>
    <td><img src="assets/app/plugins.webp" alt="Skyrim's Plugins view: a plugin needs one that is off, and its menu turns that one on"><br><b>Plugins.</b> Skyrim's load order, and what is wrong with it.</td>
    <td><img src="assets/app/downloads.webp" alt="The Downloads view, with each mod's picture"><br><b>Downloads.</b> What you got from Nexus Mods, ready to install.</td>
  </tr>
  <tr>
    <td><img src="assets/app/order.webp" alt="Three mods are dragged into another group, then Ctrl+Z puts them back"><br><b>Your order.</b> Drag several mods at once, and undo it.</td>
    <td><img src="assets/app/themes.webp" alt="Stroma's four themes, one after the other"><br><b>Your look.</b> Themes, and views you can move around.</td>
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

## How it works

Your mods stay in folders of their own. When a game starts, Stroma shows it the game's folder with your mods' files laid over it, and where two mods have the same file, the lower one in your list lies on top. What the game writes goes to a folder of its own too. So there is never anything to put back.

In the game's folder there are only two small files of Stroma's own, through which your mods load when you start the game from Steam. You can turn that off, and they are gone.

The file system behind this is Stroma's own, in Rust: [what it does, and how it compares with the ways of Mod Organizer 2 and Vortex](docs/VFS.md).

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

How to send a change: [CONTRIBUTING.md](CONTRIBUTING.md). How the code is organized: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

</details>

## Support Stroma

Stroma is free and stays free, and a donation doesn't change that: nothing is locked behind one. If it saves you some time and you'd like to give something back:

[![Donate with PayPal](assets/button-donate.svg)](https://paypal.me/Strahlimeier)

## License

[Mozilla Public License 2.0](LICENSE): Stroma's own files stay open when changed and shared, while game plugins and other work
built on it may use any license. Third-party work it includes or fetches is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Stroma isn't affiliated with the makers of these games, Nexus Mods or Microsoft.
