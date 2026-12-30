-- For tools/live/tour_hogwarts.py, never for playing: goes to the title's menu, loads the save it is told to and flies over the valley.
-- (a script mod for UE4SS. The game takes no movement on a desktop nobody sees, and its first pages only keys, which the test presses when
-- a line here says so)
local REPORT, SAVE, CHARACTER, MINUTES = "@REPORT@", "@SAVE@", @CHARACTER@, @MINUTES@
local WHAT = "@WHAT@" -- ("fly", or "save": only has the game save, for savelab_hogwarts.py)
local HIGH, FAR, SPEED = -70000, 300000, 10000 -- (centimetres: 120 m over the start, 3 km, 100 m a second)

local function say(text)
	local file = io.open(REPORT, "a")
	if file then
		file:write(text .. "\n")
		file:close()
	end
end

local function shown()
	local names = ""
	for _, widget in pairs(FindAllOf("UserWidget") or {}) do
		if widget:IsInViewport() then
			names = names .. " " .. widget:GetClass():GetFName():ToString()
		end
	end
	return names
end

local function player()
	for _, one in pairs(FindAllOf("Biped_Player") or {}) do
		if one:IsValid() and one:GetWorld():GetFName():ToString() == "Overland" then
			return one
		end
	end
end

local who, way, started
local flight = {}

local function put(x, y)
	who:K2_SetActorLocation({ X = x, Y = y, Z = HIGH }, false, {}, true)
end

-- The next way: there and back, each time beside the one before, so that other land is loaded.
local function next_way(number)
	local lane = flight.x - 60000 * ((number - 1) // 2 % 5)
	local there = number % 2 == 1
	way = { number = number, name = there and "there" or "back", x = lane, from = flight.y + (there and 0 or FAR), to = flight.y + (there and FAR or 0),
		done = 0, pictures = 0, worst = 0, over50 = 0, over100 = 0, over500 = 0 }
end

-- One picture of the flight.
local function step()
	local now = os.clock()
	way.since = way.since or now
	if now - way.since < 10 then -- (the start of the way is loaded first)
		put(way.x, way.from)
		way.last = now
		return
	end
	local took = now - way.last
	way.last, way.pictures = now, way.pictures + 1
	if way.pictures > 3 then
		way.worst = math.max(way.worst, took)
		way.over50 = way.over50 + (took > 0.05 and 1 or 0)
		way.over100 = way.over100 + (took > 0.1 and 1 or 0)
		way.over500 = way.over500 + (took > 0.5 and 1 or 0)
	end
	way.done = way.done + math.min(took, 0.25) * SPEED
	local share = math.min(1, way.done / FAR)
	put(way.x, way.from + (way.to - way.from) * share)
	if share < 1 then
		return
	end
	local at = who:K2_GetActorLocation()
	say(string.format("%s: %d pictures in %.1f s, worst %.0f ms, over 50 ms %d, over 100 ms %d, over 500 ms %d", way.name, way.pictures,
		now - way.since - 10, way.worst * 1000, way.over50, way.over100, way.over500))
	if math.abs(at.Y - way.to) > 5000 then
		say("FAILED: the flight did not get there")
	end
	say("look " .. way.name)
	if way.name == "back" then
		say("round done")
		if now - started > MINUTES * 60 then
			say("done")
			way = nil
			return
		end
	end
	next_way(way.number + 1)
end

local function fly()
	local at = who:K2_GetActorLocation()
	flight.x, flight.y, started = at.X, at.Y, os.clock()
	who:SetActorEnableCollision(false)
	next_way(1)
	-- (in the game's own thread, once for each picture: called into it from outside many times a second, UE4SS ends the game)
	LoopInGameThreadAfterFrames(1, function()
		if way then
			local fine, why = pcall(step)
			if not fine then
				way = nil
				say("FAILED: " .. tostring(why))
			end
		end
	end)
end

-- Has the game save, in each way it knows until one is taken.
local function save()
	for _, name in ipairs({ "SaveManager:AutoSaveGameData", "SaveManager:BP_AutoSaveGame", "SaveManager:UserSaveGameData", "SaveManager:AutoSaveFlush",
		"SaveManager:IsAutoSaveGameBlocked", "SaveManager:IsSaveGameBlocked", "PhoenixGameInstance:AutoSaveGameData" }) do
		local takes = name .. ":"
		StaticFindObject("/Script/Phoenix." .. name):ForEachProperty(function(one)
			takes = takes .. " " .. one:GetFName():ToString() .. " (" .. one:GetClass():GetFName():ToString() .. ")"
		end)
		say(takes)
	end
	local tries = {
		function() FindFirstOf("SaveManager"):ClearSaveGameBlocks() end,
		function() FindFirstOf("SaveManager"):BP_AutoSaveGame() end,
		function() FindFirstOf("SaveManager"):AutoSaveGameData() end,
		function() FindFirstOf("PhoenixGameInstance"):AutoSaveGameData() end,
	}
	local at = 0
	LoopInGameThreadWithDelay(12000, function()
		at = at + 1
		if tries[at] then
			local fine, why = pcall(tries[at])
			say("try " .. at .. ": " .. tostring(fine) .. " " .. tostring(why):sub(1, 200))
		elseif at == #tries + 1 then
			say("done")
		end
	end)
end

local looks, asked, in_world = 0, 0, 0
local function lead()
	if who then
		return
	end
	looks = looks + 1
	local found = player()
	if found then
		local loading = FindFirstOf("UI_BP_NewLoadingScreen_C")
		in_world = loading and loading:IsValid() and loading:IsInViewport() and 0 or in_world + 1
		if in_world >= 3 then
			who = found
			say("in the world")
			if WHAT == "save" then
				save()
			else
				fly()
			end
		end
		return
	end
	if asked > 0 then
		asked = asked + 1
		if asked == 3 or asked == 6 then
			say("key space") -- (that mods are active: loading may take longer)
		end
		return
	end
	local pages = shown()
	if pages:find("FrontEnd_Menu") then
		asked = 1
		say("loads")
		FindFirstOf("UI_BP_FrontEnd_Menu_C"):BndEvt__UI_BP_FrontEnd_Menu_UI_BP_LoadMenu_K2Node_ComponentBoundEvent_23_OnLoadSave__DelegateSignature(SAVE, CHARACTER)
	elseif pages:find("FirstTimeFlow") then -- (the first pages, terms included: the player agreed to them long ago)
		say("key f")
		if looks % 4 == 3 then
			FindFirstOf("UI_BP_FirstTimeFlow_C"):BndEvt__UI_BP_FirstTimeFlow_WBSignIn_K2Node_ComponentBoundEvent_2_WBSignInContinue__DelegateSignature()
		end
	elseif pages:find("StartPage") then
		say("key space")
	end
end

say("ready")
LoopInGameThreadWithDelay(4000, function()
	local fine, why = pcall(lead)
	if not fine then
		say("a page: " .. tostring(why):sub(1, 200))
	end
end)
