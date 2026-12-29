Scriptname StromaSaveLab extends Quest
{For tools/live/savelab.py, never for playing: the game saves by itself every 20 seconds. A hidden game takes no keys.}

Event OnInit()
	RegisterForUpdate(20.0)
EndEvent

Event OnUpdate()
	Game.RequestSave()
EndEvent
