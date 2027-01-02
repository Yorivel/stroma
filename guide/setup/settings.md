---
description: Every setting, and what it does
---

# Settings

Press `Ctrl+,`. A change counts at once. The gear beside a setting has **Reset Setting**.

- **All Games** has what counts everywhere. The tab beside it has the open game's name, with [what is set for that game](settings.md#for-one-game)
- Type what you are looking for in your own words: `dark mode`, `popup`, `vanilla`. The search also finds what isn't a setting, such as the columns of the mod list, and has a button that takes you there

## Look

| Setting                                | What it does                                                                                 |
| -------------------------------------- | -------------------------------------------------------------------------------------------- |
| **Color Theme**                        | Dark+, Light+, a high contrast version of each, and [your own themes](themes.md)             |
| **Games on Home**                      | Banners, covers or a list                                                                    |
| **Order on Home**                      | Last played first, by name, or as you dragged them                                           |
| **The Game's Color in the Status Bar** | The bar at the bottom takes the color of the open game's artwork, or the one you gave a game |
| **Where Notifications Appear**         | The corner they show in                                                                      |
| **When No Tab Is Left Open**           | What Stroma starts with then                                                                 |

## Mods

| Setting                          | What it does                                                                       |
| -------------------------------- | ---------------------------------------------------------------------------------- |
| **Turn On New Mods**             | A mod you install is on right away, in the profile you install it in               |
| **Check for Mod Updates**        | Stroma looks for your mods' updates once a day, never while a game runs            |
| **Save Mod Lists Automatically** | When off, a dot on the tab shows unsaved changes, and `Ctrl+S` saves them          |
| **Ask Before Deleting for Good** | Stroma asks a second time before it deletes something the Recycle Bin doesn't take |

## Downloads

| Setting                                  | What it does                                                         |
| ---------------------------------------- | -------------------------------------------------------------------- |
| **Mod Manager Download Opens Stroma**    | The button on Nexus Mods goes to Stroma                              |
| **Install with Stroma in File Explorer** | "Install with Stroma" when you right-click a `.zip`, `.7z` or `.rar` |

## Playing

| Setting                                 | What it does                                             |
| --------------------------------------- | -------------------------------------------------------- |
| **Lock Stroma While a Game Runs**       | Stroma locks itself while a game runs                    |
| **Notice When a Game Starts with Mods** | The small notice when a game starts from Steam with mods |

## Updates

| Setting                              | What it does                                      |
| ------------------------------------ | ------------------------------------------------- |
| **Updates of Stroma**                | Whether and when Stroma looks for its own updates |
| **Show What Is New After an Update** | Opens the release notes once                      |
| **Update Button in the Title Bar**   | Says at the top that an update is ready           |
| **Remind Me When My Version Is Old** | Once it is two months old                         |

## Advanced

| Setting                        | What it does                                                   |
| ------------------------------ | -------------------------------------------------------------- |
| **Notices You Turned Off**     | What you answered with "Don't Show Again". Bring one back here |
| **How Much Goes into the Log** | Leave it, unless someone helping you asks                      |

## For One Game

Open a tab of the game, then the settings: the second tab has the game's name.

| Setting                                   | What it does                                                                                               |
| ----------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| **Color in the Status Bar**               | Your own color for this game. **Use the Artwork's Color** goes back                                        |
| **Load Mods When Started Outside Stroma** | The game has its mods [from Steam too](../play/outside.md)                                                 |
| **Downloads Folder**                      | Where this game's downloads are kept                                                                       |
| **Own Saves**, **Own Game Settings**      | The open profile keeps [saves and settings of its own](../play/profiles.md)                                |
| **Own Game Output**                       | What the game and its mods write [stays with the open profile](../play/profiles.md#game-output-of-its-own) |
| **Main Profile**                          | Makes the open profile the one that Home and Steam play                                                    |

The color is also in the right-click menu of the status bar and of the game on Home: **Choose Game's Color...**

{% hint style="info" %}
**Rather write it yourself?** The settings are also a text file, `Settings.toml`, with a comment for each. Stroma follows your changes as soon as you save.
{% endhint %}

{% content-ref url="window.md" %}
[The Window](window.md)
{% endcontent-ref %}

{% content-ref url="update-uninstall.md" %}
[Update & Uninstall Stroma](update-uninstall.md)
{% endcontent-ref %}
