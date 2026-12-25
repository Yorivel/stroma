---
description: From the download to a game running with its first mod.
---

# Quick Setup

You need Windows 11 (64-bit) and a game installed through Steam. A free Nexus Mods account is enough for downloads.

{% stepper %}
{% step %}
### Install Stroma

Download `StromaSetup.exe` from the [latest release](https://github.com/Yorivel/stroma/releases/latest) and run it. It installs for your
Windows account only, so it doesn't ask for administrator rights.

Two of its boxes are worth leaving ticked:

- **Open Nexus Mods download links with Stroma:** the _Mod Manager Download_ button on Nexus Mods then sends mods straight to Stroma.
- **Add "Install with Stroma" to the right-click menu:** for `.zip`, `.7z` and `.rar` files you already have.

You can change both later in Stroma's settings.
{% endstep %}

{% step %}
### Sign in and pick a theme

Stroma greets you with two short pages.

1. **Continue with Nexus Mods** opens a page in your browser. Copy your **Personal API Key** there, paste it into Stroma and press **Sign In**.
   You can also **Continue without Signing In** and do it later.
2. Pick a colour theme, then **Get Started**.

{% hint style="warning" %}
Your API key works like a password. Paste it only into Stroma, never into a chat, a screenshot or a bug report.
{% endhint %}
{% endstep %}

{% step %}
### Add your game

Home has a button for each supported game it finds in Steam. Press it, or **Add a Game...** to see every Steam game you have installed.

Stroma asks where the game's mods should live. The first answer, a `StromaLibrary` folder on the game's own drive, is right for most people.

It then compares the game's folder with what Steam installed:

- **As Steam installed it:** press **Continue**.
- **Extra or changed files found:** this is normal if you modded the game before. **Clean Up...** moves them out of the game into its library
  folder, where you can put them back or make a mod of them. **Not Now** leaves everything as it is, but the game doesn't start with mods until
  the folder is clean.

Some games also ask whether to play your mods when you start them outside Stroma, from Steam for example. Read
the note about online games there before you turn it on: online modes can ban modded games.
{% endstep %}

{% step %}
### Install a mod

Any of these works:

- On the mod's Nexus Mods page, press **Mod Manager Download**. Stroma downloads it; then press **Install** in the notification or in the
  Downloads view.
- Drag a `.zip`, `.7z` or `.rar` file from Windows onto the mod list.
- Right-click the file in Windows and choose **Install with Stroma**. Have the game open in Stroma first.

If the mod has options, Stroma asks for them first. The mod then appears in your list with a tick, which means it is on.
{% endstep %}

{% step %}
### Play

Press the play button (▷, **Launch Profile**) at the top right of the mod list. The first start takes longer, because Stroma reads the game's files and prepares the
mods.

While the game runs, Stroma locks itself so that no file changes under the game. Its card says which profile is playing and whether the mods
came in.
{% endstep %}
{% endstepper %}

## If something isn't right

| What you see                          | What to do                                                                                                             |
| ------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| No games to add                       | Stroma finds games installed through Steam. Install the game there first.                                              |
| "Wasn't Started" with a list of files | The game's folder isn't as Steam installed it. Use **Clean Up...**, let Steam restore its own files, then check again. |
| The game runs without a mod           | Look for its tick in the list, then at the flags beside its name. They mark conflicts and missing requirements.        |
| You want to play once without mods    | Right-click the game on Home and choose **Play Vanilla**.                                                              |
