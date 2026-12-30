Scriptname StromaTour extends Quest
{For tools/live/tour.py, never for playing: plays the loaded game by itself, as a hidden game takes no keys. It runs at several
speeds, travels, fights and uses what the mods add, and writes each step with what it measured to the scripts' log.}

Actor player
ObjectReference goal
ObjectReference start
bool streams = false ; (tour.py turns this on: only the fast run across the map)

Event OnInit()
	RegisterForSingleUpdate(8.0)
EndEvent

Event OnUpdate()
	player = Game.GetPlayer()
	Debug.SetGodMode(true)
	Game.ForceThirdPerson()
	start = player.PlaceAtMe(Game.GetForm(0x3B), 1, true) ; (a marker that shows nothing)
	(Game.GetForm(0x38) as GlobalVariable).SetValue(12.0) ; (the hour: pictures need light)
	Plugins()
	if streams
		Stream()
	else
		Speeds()
		Keys()
		Bodies()
		Bones()
		Fight()
		Travel()
		Skies()
	endif
	Game.RequestSave()
	Utility.Wait(5.0)
	Say("done")
EndEvent

Function Say(string text)
	Debug.Trace("STROMA LAB " + text)
EndFunction

; What the game loaded, in its order: the same in two managers, or their runs can't be compared.
Function Plugins()
	int at = 0
	while at < Game.GetModCount()
		Say("plugin " + at + " " + Game.GetModName(at))
		at += 1
	endwhile
	at = 0
	while at < Game.GetLightModCount()
		Say("light plugin " + at + " " + Game.GetLightModName(at))
		at += 1
	endwhile
EndFunction

; A step to take a picture of: it stays as it is for a while.
Function Show(string what)
	Say("look " + what)
	Utility.Wait(6.0)
EndFunction

float Function Apart(float x, float y)
	float a = player.GetPositionX() - x
	float b = player.GetPositionY() - y
	return Math.sqrt(a * a + b * b)
EndFunction

; How far the player gets in `seconds` towards a place in front, at a share of the usual speed.
Function RunAt(float speed, string what)
	player.ForceActorValue("SpeedMult", speed)
	player.ModActorValue("CarryWeight", 1.0) ; (the game looks at the speed again only when something else changes)
	goal.MoveTo(player, 6000.0 * Math.sin(player.GetAngleZ()), 6000.0 * Math.cos(player.GetAngleZ()), 0.0)
	Game.SetPlayerAIDriven(true)
	float x = player.GetPositionX()
	float y = player.GetPositionY()
	GotoState("Running") ; (the walk ends only at the goal: it runs beside what measures it)
	RegisterForSingleUpdate(0.1)
	Utility.Wait(1.0)
	int asked = 1
	while Apart(x, y) < 10.0 && asked < 5 ; (now and then the walk before it isn't over yet, and this one is lost)
		RegisterForSingleUpdate(0.1)
		Utility.Wait(1.0)
		asked += 1
	endwhile
	x = player.GetPositionX()
	y = player.GetPositionY()
	float since = Utility.GetCurrentRealTime()
	Utility.Wait(3.0)
	Say("look " + what)
	bool runs = player.IsRunning() || player.IsSprinting()
	Utility.Wait(3.0)
	Say(what + ": " + Apart(x, y) as int + " units in " + (Utility.GetCurrentRealTime() - since) + " s, runs " + runs + ", asked " + asked)
	GotoState("")
	Game.SetPlayerAIDriven(false)
	Utility.Wait(1.0)
EndFunction

State Running
	Event OnUpdate()
		player.PathToReference(goal, 1.0)
	EndEvent
EndState

Function Speeds()
	goal = player.PlaceAtMe(Game.GetForm(0x3B))
	RunAt(100.0, "usual speed")
	player.SetAngle(0.0, 0.0, player.GetAngleZ() + 180.0)
	RunAt(300.0, "three times as fast")
	player.SetAngle(0.0, 0.0, player.GetAngleZ() + 180.0)
	RunAt(50.0, "half as fast")
	player.ForceActorValue("SpeedMult", 100.0)
	player.ModActorValue("CarryWeight", -3.0)
EndFunction

; The same with the player's own keys, as SKSE presses them.
Function Keys()
	float x = player.GetPositionX()
	float y = player.GetPositionY()
	int forward = Input.GetMappedKey("Forward")
	Input.HoldKey(forward)
	Utility.Wait(3.0)
	Input.ReleaseKey(forward)
	Say("key forward (" + forward + "): " + Apart(x, y) as int + " units in 3 s")
	float z = player.GetPositionZ()
	Input.TapKey(Input.GetMappedKey("Jump"))
	Utility.Wait(0.4)
	Say("key jump: " + (player.GetPositionZ() - z) as int + " units up")
	Utility.Wait(2.0)
	RegisterForMenu("InventoryMenu")
	Input.TapKey(Input.GetMappedKey("Quick Inventory"))
	Utility.WaitMenuMode(3.0)
	Say("key inventory: open " + UI.IsMenuOpen("InventoryMenu"))
	Say("look inventory")
	Utility.WaitMenuMode(6.0)
	if UI.IsMenuOpen("InventoryMenu")
		Input.TapKey(Input.GetMappedKey("Tween Menu"))
		Utility.WaitMenuMode(2.0)
	endif
EndFunction

; BodySlide's outfits and body on somebody it is made for, and the sliders built into them.
Function Bodies()
	Actor woman = player.PlaceAtMe(Game.GetForm(0xA2C8E)) as Actor
	Utility.Wait(3.0)
	woman.MoveTo(player, 130.0 * Math.sin(player.GetAngleZ()), 130.0 * Math.cos(player.GetAngleZ()), 0.0)
	woman.SetDontMove(true)
	Say("somebody: " + woman.GetActorBase().GetName() + ", loaded " + woman.Is3DLoaded() + ", woman " + (woman.GetActorBase().GetSex() == 1))
	Form cuirass = Game.GetForm(0x12E49)
	woman.EquipItem(cuirass, false, true)
	Utility.Wait(1.0)
	Say("wears iron " + woman.IsEquipped(cuirass))
	Show("iron")
	Form clothes = Game.GetForm(0x209A6)
	woman.EquipItem(clothes, false, true)
	Show("clothes")
	Say("RaceMenu " + NiOverride.GetScriptVersion())
	NiOverride.SetBodyMorph(woman, "Waist", "StromaTour", 1.0)
	NiOverride.SetBodyMorph(woman, "Belly", "StromaTour", 2.0)
	NiOverride.UpdateModelWeight(woman)
	Show("belly slider")
	woman.Disable()
EndFunction

; The skeleton's own nodes (XPMSSE), moved by RaceMenu, and what the behaviour files (Pandora) know.
Function Bones()
	Say("nodes: sword on the back " + NetImmerse.HasNode(player, "WeaponSwordOnBack", false) + ", left staff " + NetImmerse.HasNode(player, "WeaponStaffLeft", false))
	bool woman = player.GetActorBase().GetSex() == 1
	NiOverride.AddNodeTransformScale(player, false, woman, "NPC Head [Head]", "StromaTour", 2.5)
	NiOverride.UpdateNodeTransform(player, false, woman, "NPC Head [Head]")
	Utility.Wait(0.5)
	Say("head is " + NetImmerse.GetNodeScale(player, "NPC Head [Head]", false))
	Show("large head")
	NiOverride.RemoveNodeTransformScale(player, false, woman, "NPC Head [Head]", "StromaTour")
	NiOverride.UpdateNodeTransform(player, false, woman, "NPC Head [Head]")
	Say("animations' version " + player.GetAnimationVariableInt("FNISmajor") + "." + player.GetAnimationVariableInt("FNISminor"))
EndFunction

Function Fight()
	Form sword = Game.GetForm(0x12EB7)
	player.EquipItem(sword, false, true)
	Actor wolf = player.PlaceAtMe(Game.GetForm(0x23ABE)) as Actor
	Utility.Wait(1.0)
	wolf.StartCombat(player)
	player.DrawWeapon()
	Utility.Wait(1.5)
	float health = wolf.GetActorValue("Health")
	int blow = 0
	while blow < 8 && !wolf.IsDead()
		player.SetAngle(0.0, 0.0, player.GetAngleZ() + player.GetHeadingAngle(wolf))
		Debug.SendAnimationEvent(player, "attackStart")
		Utility.Wait(1.2)
		if blow == 1
			Say("look fight")
		endif
		blow += 1
	endwhile
	Say("fight: " + blow + " blows, wolf from " + health + " to " + wolf.GetActorValue("Health") + ", in combat " + wolf.IsInCombat())
	wolf.Disable()
	player.SheatheWeapon()
	Utility.Wait(2.0)
EndFunction

; Indoors, a village, and Whiterun's roofs from far away: those are DynDOLOD's and TexGen's.
Function Travel()
	Debug.CenterOnCellAndWait("WhiterunBanneredMare")
	Say("inside " + player.IsInInterior() + ", " + player.GetParentCell())
	Show("inn")
	; (straight from inside to a cell outside, the game crashes as it draws, in every mod manager)
	player.MoveTo(start)
	Utility.Wait(3.0)
	Say("back outside " + !player.IsInInterior())
	Debug.CenterOnCellAndWait("Riverwood")
	Say("outside " + !player.IsInInterior() + " at " + player.GetPositionX() as int + ", " + player.GetPositionY() as int + ", " + player.GetPositionZ() as int)
	Show("Riverwood")
	Game.ForceFirstPerson() ; (the camera behind somebody doesn't turn along)
	Far(20000.0, -32000.0, 12000.0, 0.0, "Whiterun from the south")
	Far(42000.0, -6000.0, 6000.0, 270.0, "Whiterun from the east")
	Far(-10000.0, 40000.0, 20000.0, 150.0, "far mountains")
	Game.ForceThirdPerson()
EndFunction

; A look from a place in the air.
Function Far(float x, float y, float z, float angle, string what)
	player.SetPosition(x, y, z)
	Utility.Wait(6.0)
	player.SetPosition(x, y, z)
	player.SetAngle(5.0, 0.0, angle)
	player.SetDontMove(true)
	Utility.Wait(1.0)
	Say("look " + what)
	Utility.Wait(5.0)
	Say(what + " at " + player.GetPositionX() as int + ", " + player.GetPositionY() as int + ", " + player.GetPositionZ() as int)
	player.SetDontMove(false)
EndFunction

Function Skies()
	Debug.CenterOnCellAndWait("Riverwood")
	Weather rain = Weather.FindWeather(2)
	rain.ForceActive(true)
	Show("rain")
	(Game.GetForm(0x38) as GlobalVariable).SetValue(0.0)
	Show("night")
	Weather.ReleaseOverride()
EndFunction

; Straight across the map and back, through everything in the way and far faster than anybody travels, so that the game has to load
; the land all the time. On the way back much of it is in Windows' memory. The game moves the player along a line by itself: keys
; do nothing here with collisions off, and this way every run is the same.
Function Stream()
	Game.ForceFirstPerson()
	Debug.ToggleCollisions()
	player.SetPosition(-140000.0, 16000.0, 5000.0)
	Utility.Wait(10.0)
	Leg("there", 90.0, 130000.0)
	Leg("back", 270.0, -140000.0)
	player.MoveTo(start)
	Debug.ToggleCollisions()
	Utility.Wait(3.0)
EndFunction

; One way of it, east or west, until `end`: 7,500 units a second are almost two of the squares the land is loaded in.
Function Leg(string what, float angle, float end)
	float x = player.GetPositionX()
	float y = player.GetPositionY()
	float since = Utility.GetCurrentRealTime()
	float before = x - 1000.0
	Say("stream " + what + " begins")
	player.TranslateTo(end, 16000.0, 5000.0, 0.0, 0.0, angle, 7500.0)
	while Math.abs(player.GetPositionX() - end) > 500.0 && Math.abs(player.GetPositionX() - before) > 100.0
		before = player.GetPositionX()
		Utility.Wait(1.0)
		Say("at " + player.GetPositionX() as int + ", " + player.GetPositionY() as int + ", " + player.GetPositionZ() as int)
	endwhile
	Say("stream " + what + " ends")
	player.StopTranslation()
	Say(what + ": " + Apart(x, y) as int + " units in " + (Utility.GetCurrentRealTime() - since) + " s")
	Utility.Wait(4.0)
	Say("look " + what)
	Utility.Wait(4.0)
EndFunction
