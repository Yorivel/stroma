---
description: Effects over any game's picture, with presets for each profile
---

# ReShade

ReShade changes how a game looks: colors, sharpness, light. Stroma installs it for you, puts it where the game needs it, and updates it with a click. **Check for Mod Updates** in the **Mods** menu tells you when there is a newer one.

## Install It

1. Open your game and choose **Install ReShade...** in the **Mods** menu
2. Press **Install**. If one of your mods needs ReShade's add-ons, press **Install with Add-Ons** instead: Stroma tells you
3. Start the game and press `Home`

ReShade is now a mod in your list. Turn it off, and the game looks as before.

{% hint style="warning" %}
**Online games:** an anti-cheat may ban you for ReShade, above all for the one with add-ons. Stroma warns you before the install when it finds one.
{% endhint %}

## Use a Preset

A preset is a finished look. Install one from Nexus Mods like any mod, then double-click ReShade in your list. Its **ReShade** tab lists every preset you have:

![ReShade's tab with the presets of three mods, which need 21 effects that aren't there yet](../.gitbook/assets/reshade.webp)

- Double-click a preset to use it
- Drop a preset's `.ini` file on the list to add it, or press **Add Preset...**
- **Get Missing Effects** downloads what a preset needs and you don't have yet
- **Get Effects...** has more effects to try out in the game

{% hint style="info" %}
**Every profile has its own look.** What you change in ReShade while you play stays in that profile. A mod's preset is copied when you use it, so an update of the mod doesn't undo your changes.
{% endhint %}

## Hide the Banner

ReShade shows a banner each time the game starts. Tick **Hide the banner at the game's start** in the same tab. You still see it when something is wrong, or for a moment while the game is using the internet: ReShade turns add-ons off then, and hiding the banner is one.

<details>
<summary>Something isn't right</summary>

| What you see                            | What to do                                                                             |
| --------------------------------------- | -------------------------------------------------------------------------------------- |
| Stroma says it can't be installed       | The game draws with Vulkan or Direct3D 8. ReShade needs its own setup there            |
| Nothing opens in the game               | The tab says which key opens ReShade: a preset's mod can bring another one than `Home` |
| A preset has a **!**                    | It needs effects you don't have. Point at it to see which                              |
| An effect is in none of the collections | Look on the preset's page. Some are sold or offered by their author only               |
| It says the game's folder has another   | Press **Check Game Files** there and take the old one out. Then yours is used          |
| A mod's add-on does nothing             | Tick **Load add-ons**                                                                  |

</details>

{% content-ref url="profiles.md" %}
[Profiles, Saves & Settings](profiles.md)
{% endcontent-ref %}
