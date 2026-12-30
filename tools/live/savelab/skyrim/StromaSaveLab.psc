Scriptname StromaSaveLab extends Quest
{For tools/live/savelab.py, never for playing: the game saves by itself every 20 seconds. A hidden game takes no keys. Before it, it
writes to the scripts' log where the player is, how many of the made-up mod's item the player and a chest have, whether its ring is
worn, how far its quest is and what its script remembers.}

ObjectReference Chest

; (a function: the value of a variable comes from the save)
int Function Give()
	return 0
EndFunction

; (whether the player goes to the made-up mod's room)
bool Function Goes()
	return false
EndFunction

Event OnInit()
	RegisterForUpdate(20.0)
EndEvent

Event OnUpdate()
	Form thing = Game.GetFormFromFile(0x801, "StromaLabThings.esp")
	Actor player = Game.GetPlayer()
	if thing
		Form ring = Game.GetFormFromFile(0x803, "StromaLabThings.esp")
		Quest keeper = Game.GetFormFromFile(0x800, "StromaLabThings.esp") as Quest
		if Give() > 0
			player.AddItem(thing, Give(), true)
			Chest = player.PlaceAtMe(Game.GetFormFromFile(0x802, "StromaSaveLab.esp"), 1, true)
			Chest.AddItem(thing, Give() + 1, true)
			player.AddItem(ring, 1, true)
			player.EquipItem(ring, false, true)
			keeper.SetStage(30)
			Utility.Wait(1.0)
		endif
		int stored = -1
		if Chest
			stored = Chest.GetItemCount(thing)
		endif
		if Goes()
			player.MoveTo(Game.GetFormFromFile(0x805, "StromaLabThings.esp") as ObjectReference)
			Utility.Wait(3.0)
		endif
		Debug.Trace("STROMA LAB items " + player.GetItemCount(thing) + ", in the chest " + stored + ", remembers " + (keeper as StromaLabThings).Ask() + ", rings " + player.GetItemCount(ring) + ", worn " + player.IsEquipped(ring) + ", quest at " + keeper.GetStage())
	else
		Debug.Trace("STROMA LAB the mod isn't there")
	endif
	Debug.Trace("STROMA LAB in " + player.GetParentCell() + ", inside " + player.IsInInterior() + ", at " + player.GetPositionX() as int + ", " + player.GetPositionY() as int + ", " + player.GetPositionZ() as int)
	Game.RequestSave()
EndEvent
