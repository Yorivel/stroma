/*
 * For tools/live/savelab.py, never for playing: the game loads its last save by itself, and saves once after a while. A hidden
 * game takes no keys. It doesn't save while the game's cloud saves are on, which would send the save to an account.
 */

// (savelab.py puts the step's name here, the item it asks about, and how many of it Geralt is to get)
function StromaSaveLabStep() : string { return "step"; }
function StromaSaveLabItem() : name { return 'none'; }
function StromaSaveLabGift() : int { return 0; }

@wrapMethod(CR4IngameMenu)
function OnConfigUI()
{
	wrappedMethod();
	if (isMainMenu)
	{
		theGame.LoadLastGameInit();
	}
}

@wrapMethod(W3PlayerWitcher)
function OnSpawned(spawnData : SEntitySpawnData)
{
	wrappedMethod(spawnData);
	AddTimer('StromaSaveLab', 15.0, true);
}

@addMethod(W3PlayerWitcher)
timer function StromaSaveLab(passed : float, id : int)
{
	if (theGame.GetInGameConfigWrapper().GetVarValue('Gameplay', 'CrossProgression') != "false")
	{
		theGame.GetGuiManager().ShowNotification("Save lab: cloud saves are on, so it does not save", 14000);
	}
	else
	{
		// (a fact of the save: savelab.py reads there how many of the item were left when it was loaded)
		FactsAdd("stroma_lab_" + StromaSaveLabStep() + "_had_" + inv.GetItemQuantityByName(StromaSaveLabItem()));
		if (StromaSaveLabGift() > 0)
		{
			inv.AddAnItem(StromaSaveLabItem(), StromaSaveLabGift());
		}
		theGame.GetGuiManager().ShowNotification("Save lab: saving, locked: " + theGame.AreSavesLocked(), 14000);
		theGame.RequestAutoSave("save lab", true);
	}
}
