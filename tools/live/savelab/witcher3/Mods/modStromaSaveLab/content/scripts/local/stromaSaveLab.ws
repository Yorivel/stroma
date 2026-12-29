/*
 * For tools/live/savelab.py, never for playing: the game loads its last save by itself, and saves once after a while. A hidden
 * game takes no keys. It doesn't save while the game is signed in to an account, which would send the save there.
 */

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
	if (theGame.IsGalaxyUserSignedIn())
	{
		theGame.GetGuiManager().ShowNotification("Save lab: signed in, so it does not save");
	}
	else
	{
		theGame.GetGuiManager().ShowNotification("Save lab: saving, locked: " + theGame.AreSavesLocked());
		theGame.SaveGame(SGT_QuickSave, -1);
	}
}
