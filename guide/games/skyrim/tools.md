---
description: LOOT, SSEEdit, DynDOLOD and others
---

# Skyrim's Tools

Stroma knows the usual tools and sets them up by itself: LOOT, SSEEdit, DynDOLOD, TexGen, xLODGen, BodySlide, Outfit Studio, Nemesis, Pandora, Synthesis, Wrye Bash and more.

- **Already on your PC?** Press **Add Tool...** in the **Tools** view. It offers the ones it finds
- **From Nexus Mods?** Install it like a mod. Stroma sees that it's a tool and puts it in **Tools**

Always start them from Stroma, or they don't see your mods.

## Sort with LOOT

1. Start **LOOT** from the **Tools** view and let it sort
2. Apply the order and close LOOT
3. Your profile takes the new order over. The notification says what changed and has **Undo**

## Tools That Make Files

BodySlide, Nemesis and Pandora make files that the game needs. Give them a mod of their own:

1. Right-click the tool and choose **Choose Output Mod...**
2. Pick **New Mod**. Stroma names it after the tool, like **BodySlide Output**
3. Run the tool. BodySlide asks for your game the first time: press **Choose Game** beside Skyrim Special Edition

Now you can switch the tool's work on and off like any other mod.

When the mods it was made with change, it gets a warning sign. Hold the mouse over the sign to see which mods those are. To bring it up to date, right-click it and choose **Run BodySlide Again**. If the change doesn't matter to you, choose **Dismiss Outdated Note**. TexGen's and DynDOLOD's mods have this too.

## Clean Plugins with SSEEdit

Some plugins carry leftovers from when they were made. DynDOLOD stops when it finds them, also in the game's own plugins, and names the ones to clean:

1. Right-click **SSEEdit Quick Auto Clean** and choose **Choose Output Mod...**, then **New Mod**
2. Run it. Tick the plugin that was named and press **OK**
3. Wait until it says that it's done, and close it
4. Do the same for each plugin, then turn the new mod on

The cleaned copies are in that mod. The game's own files stay as they are: turn the mod off, and nothing was ever cleaned. The big ones take a few minutes.

## Distant Land with TexGen and DynDOLOD

You need [DynDOLOD](https://www.nexusmods.com/skyrimspecialedition/mods/68518) itself, and [DynDOLOD Resources](https://www.nexusmods.com/skyrimspecialedition/mods/52897) as a mod.

1. Run **TexGen**, press **Start**, and at the end **Exit TexGen**
2. Stroma says how many files it made. Press **Make a Mod**
3. Do the same with **DynDOLOD**
4. Keep both mods on, below all others

DynDOLOD ends with an error and names a plugin to clean? [Clean it](#clean-plugins-with-sseedit), then run DynDOLOD again. Stroma tells you when what it made isn't finished.

When you change your mods, run both again. They start from scratch, without what they made last time. The button then says **Update**, and the old files make room for the new ones. Missed the message? Right-click the tool: the entry is there until you use it.

{% content-ref url="../../play/tools.md" %}
[Tools](../../play/tools.md)
{% endcontent-ref %}

{% content-ref url="plugins.md" %}
[Plugins](plugins.md)
{% endcontent-ref %}
