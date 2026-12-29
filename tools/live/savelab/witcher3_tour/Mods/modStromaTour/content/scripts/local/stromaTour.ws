/*
 * For tools/live/tour_witcher.py, never for playing: the game loads its last save by itself, then plays a while alone and says what
 * came of it. A script can't write files, so what it says goes into the game's own settings (a group of ours, one text that grows,
 * its lines apart by "|"), and to the scripts' log for a game that keeps one.
 */

function StromaTourSay(text : string)
{
	var said : string;

	said = theGame.GetInGameConfigWrapper().GetVarValue('StromaTour', 'Said');
	theGame.GetInGameConfigWrapper().SetVarValue('StromaTour', 'Said', said + "|" + text);
	theGame.SaveUserSettings();
	LogChannel('StromaTour', text);
}

@wrapMethod(CR4IngameMenu)
function OnConfigUI()
{
	wrappedMethod();
	if (isMainMenu)
	{
		theGame.GetInGameConfigWrapper().SetVarValue('StromaTour', 'Said', "menu");
		theGame.SaveUserSettings();
		theGame.LoadLastGameInit();
	}
}

@addField(W3PlayerWitcher)
var stromaTourStep : int;
@addField(W3PlayerWitcher)
var stromaTourFrom : Vector;
@addField(W3PlayerWitcher)
var stromaTourWolf : CActor;

@wrapMethod(W3PlayerWitcher)
function OnSpawned(spawnData : SEntitySpawnData)
{
	wrappedMethod(spawnData);
	stromaTourStep = 0;
	AddTimer('StromaTour', 6.0, true);
}

@addMethod(W3PlayerWitcher)
function StromaTourAhead(metres : float) : Vector
{
	return GetWorldPosition() + VecFromHeading(GetHeading()) * metres;
}

@addMethod(W3PlayerWitcher)
function StromaTourWent(how : string)
{
	StromaTourSay(how + " " + FloatToStringPrec(VecDistance(stromaTourFrom, GetWorldPosition()), 1) + " m");
	stromaTourFrom = GetWorldPosition();
}

@addMethod(W3PlayerWitcher)
timer function StromaTour(passed : float, id : int)
{
	var template : CEntityTemplate;
	var place : Vector;

	if (theGame.IsBlackscreen() || theGame.IsLoadingScreenVideoPlaying())
	{
		return;
	}
	stromaTourStep += 1;
	switch (stromaTourStep)
	{
		case 1:
			StromaTourSay("loaded");
			SetImmortalityMode(AIM_Invulnerable, AIC_Scene);
			stromaTourFrom = GetWorldPosition();
			ActionMoveToAsync(StromaTourAhead(30), MT_Walk);
			break;
		case 2:
			StromaTourWent("walked");
			ActionMoveToAsync(StromaTourAhead(60), MT_Run);
			break;
		case 3:
			StromaTourWent("ran");
			ActionMoveToAsync(StromaTourAhead(90), MT_Sprint);
			break;
		case 4:
			StromaTourWent("sprinted");
			StromaTourSay("look moving");
			theGame.OnSpawnPlayerHorse();
			break;
		case 5:
			if (GetHorseWithInventory())
			{
				StromaTourSay("horse here");
			}
			template = (CEntityTemplate)LoadResource("characters\npc_entities\monsters\wolf_lvl1.w2ent", true);
			stromaTourWolf = (CActor)theGame.CreateEntity(template, StromaTourAhead(3), GetWorldRotation());
			if (stromaTourWolf)
			{
				StromaTourSay("wolf here");
			}
			stromaTourWolf.SetTemporaryAttitudeGroup('hostile_to_player', AGP_Default);
			break;
		case 6:
			StromaTourSay("look wolf");
			stromaTourWolf.Kill('StromaTour', true, this);
			break;
		case 7:
			StromaTourSay("wolf lives " + stromaTourWolf.IsAlive());
			theGame.SetGameTime(GameTimeCreate(GameTimeDays(theGame.GetGameTime()), 23, 0, 0), false);
			RequestWeatherChangeTo('WT_Rain_Storm', 1.0, false);
			break;
		case 8:
			StromaTourSay("weather " + GetWeatherConditionName());
			StromaTourSay("look night and rain");
			theGame.SetGameTime(GameTimeCreate(GameTimeDays(theGame.GetGameTime()) + 1, 12, 0, 0), false);
			RequestWeatherChangeTo('WT_Clear', 1.0, false);
			break;
		case 9:
			// (the game doesn't save in a fight, and what waits elsewhere may start one: first the save, then the way there)
			if (theGame.GetInGameConfigWrapper().GetVarValue('Gameplay', 'CrossProgression') != "false")
			{
				StromaTourSay("cloud saves are on: not saved");
			}
			else
			{
				theGame.RequestAutoSave("tour", true);
			}
			break;
		case 11:
			stromaTourFrom = GetWorldPosition();
			place = StromaTourAhead(150);
			if (theGame.GetWorld().NavigationFindSafeSpot(place, 0.5, 60, place))
			{
				Teleport(place);
			}
			break;
		case 12:
			StromaTourWent("travelled");
			StromaTourSay("look elsewhere");
			break;
		case 13:
			StromaTourSay("done");
			RemoveTimer('StromaTour');
			break;
	}
}
