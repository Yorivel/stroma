Scriptname StromaSaveLab extends Quest
{For tools/live/savelab.py, never for playing: the game saves by itself every 20 seconds. A hidden game takes no keys. Before it, it
writes to the scripts' log how many of the made-up mod's item the player and a chest have and what its script remembers.}

ObjectReference Chest

; (a function: the value of a variable comes from the save)
int Function Give()
	return 0
EndFunction

Event OnInit()
	RegisterForUpdate(20.0)
EndEvent

Event OnUpdate()
	Form thing = Game.GetFormFromFile(0x801, "StromaLabThings.esp")
	if thing
		if Give() > 0
			Game.GetPlayer().AddItem(thing, Give(), true)
			Chest = Game.GetPlayer().PlaceAtMe(Game.GetFormFromFile(0x802, "StromaSaveLab.esp"), 1, true)
			Chest.AddItem(thing, Give() + 1, true)
		endif
		int stored = -1
		if Chest
			stored = Chest.GetItemCount(thing)
		endif
		Quest keeper = Game.GetFormFromFile(0x800, "StromaLabThings.esp") as Quest
		Debug.Trace("STROMA LAB items " + Game.GetPlayer().GetItemCount(thing) + ", in the chest " + stored + ", remembers " + (keeper as StromaLabThings).Ask())
	else
		Debug.Trace("STROMA LAB the mod isn't there")
	endif
	Game.RequestSave()
EndEvent
