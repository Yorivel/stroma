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

// (tour_witcher.py turns this on: only the fast flight over the land)
function StromaTourStreams() : bool
{
	return false;
}

// (and this one with `minutes=`: the save just made is loaded at the end, and the tour begins again)
function StromaTourGoesOn() : bool
{
	return 0 > 1;
}

@addField(W3PlayerWitcher)
var stromaTourStep : int;
@addField(W3PlayerWitcher)
var stromaTourFrom : Vector;
@addField(W3PlayerWitcher)
var stromaTourHome : Vector;
@addField(W3PlayerWitcher)
var stromaTourTurned : EulerAngles;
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

@addField(W3PlayerWitcher)
var stromaFlightFrom : Vector;
@addField(W3PlayerWitcher)
var stromaFlightTo : Vector;
@addField(W3PlayerWitcher)
var stromaFlightWays : int;
@addField(W3PlayerWitcher)
var stromaFlightPictures : int;
@addField(W3PlayerWitcher)
var stromaFlightOver50 : int;
@addField(W3PlayerWitcher)
var stromaFlightOver100 : int;
@addField(W3PlayerWitcher)
var stromaFlightOver500 : int;
@addField(W3PlayerWitcher)
var stromaFlightDone : float;
@addField(W3PlayerWitcher)
var stromaFlightLast : float;
@addField(W3PlayerWitcher)
var stromaFlightSince : float;
@addField(W3PlayerWitcher)
var stromaFlightWorst : float;
@addField(W3PlayerWitcher)
var stromaFlightLost : float;

// Straight over the land, through whatever stands in the way and far faster than any horse, so that the game has to load all the
// time. The player is moved a little with each picture, and each picture's time is measured here: no plugin loads in this game.
@addMethod(W3PlayerWitcher)
function StromaTourFly(from : Vector, to : Vector)
{
	stromaFlightFrom = from;
	stromaFlightTo = to;
	stromaFlightDone = 0;
	stromaFlightLast = 0;
	EnableCollisions(false);
	Teleport(from);
	AddTimer('StromaTourFlight', 0.001, true);
}

@addMethod(W3PlayerWitcher)
timer function StromaTourFlight(passed : float, id : int)
{
	var now, took, share : float;
	var whole : float = VecDistance(stromaFlightFrom, stromaFlightTo);
	var way : string;

	now = theGame.GetEngineTimeAsSeconds();
	if (stromaFlightLast == 0)
	{
		stromaFlightLast = now;
		stromaFlightSince = now;
	}
	if (now - stromaFlightSince < 10) // (the start of the way is loaded first)
	{
		Teleport(stromaFlightFrom);
		stromaFlightLast = now;
		return;
	}
	if (stromaFlightWays == 0)
	{
		way = "there";
	}
	else
	{
		way = "back";
	}
	took = now - stromaFlightLast;
	stromaFlightLast = now;
	if (stromaFlightDone == 0)
	{
		StromaTourSay("stream " + way + " begins");
		stromaFlightPictures = 0;
		stromaFlightOver50 = 0;
		stromaFlightOver100 = 0;
		stromaFlightOver500 = 0;
		stromaFlightWorst = 0;
		stromaFlightLost = 0;
		stromaFlightDone = 0.01;
		return;
	}
	stromaFlightPictures += 1;
	if (stromaFlightPictures > 5) // (saying something writes a file, which takes a moment)
	{
		stromaFlightWorst = MaxF(stromaFlightWorst, took);
		if (took > 0.05)
		{
			stromaFlightOver50 += 1;
			stromaFlightLost += took - 0.05;
		}
		if (took > 0.1)
		{
			stromaFlightOver100 += 1;
		}
		if (took > 0.5)
		{
			stromaFlightOver500 += 1;
		}
	}
	stromaFlightDone += MinF(took, 0.25) * 80;
	share = MinF(1, stromaFlightDone / whole);
	Teleport(stromaFlightFrom + (stromaFlightTo - stromaFlightFrom) * share);
	if (share < 1)
	{
		return;
	}
	StromaTourSay(way + ": " + FloatToStringPrec(whole, 0) + " m in " + FloatToStringPrec(now - stromaFlightSince - 10, 1) + " s, " + stromaFlightPictures
		+ " pictures, worst " + FloatToStringPrec(stromaFlightWorst * 1000, 0) + " ms, over 50 ms " + stromaFlightOver50 + ", over 100 ms " + stromaFlightOver100
		+ ", over 500 ms " + stromaFlightOver500 + ", s lost " + FloatToStringPrec(stromaFlightLost, 2));
	StromaTourSay("look " + way);
	RemoveTimer('StromaTourFlight');
	stromaFlightWays += 1;
	if (stromaFlightWays == 1)
	{
		StromaTourFly(stromaFlightTo, stromaFlightFrom);
	}
	else
	{
		StromaTourSay("done");
	}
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
			if (StromaTourGoesOn()) // (each round's text begins anew: the game cuts a setting off after some 4000 letters)
			{
				theGame.GetInGameConfigWrapper().SetVarValue('StromaTour', 'Said', "menu");
			}
			StromaTourSay("loaded");
			SetImmortalityMode(AIM_Invulnerable, AIC_Scene);
			if (StromaTourStreams())
			{
				StromaTourSay("in " + theGame.GetWorld().GetDepotPath() + " at " + VecToString(GetWorldPosition()));
				RemoveTimer('StromaTour');
				// (Novigrad and south through Velen: the most the game has to load anywhere)
				StromaTourFly(Vector(700, 2000, 70), Vector(700, -1000, 70));
				return;
			}
			stromaTourFrom = GetWorldPosition();
			stromaTourHome = stromaTourFrom;
			stromaTourTurned = GetWorldRotation();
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
			if (StromaTourGoesOn()) // (the next round begins with this save: where this one began, with the way ahead free)
			{
				TeleportWithRotation(stromaTourHome, stromaTourTurned);
			}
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
			RemoveTimer('StromaTour');
			if (StromaTourGoesOn())
			{
				StromaTourSay("round done");
				theGame.LoadLastGameInit();
				return;
			}
			StromaTourSay("done");
			break;
	}
}
