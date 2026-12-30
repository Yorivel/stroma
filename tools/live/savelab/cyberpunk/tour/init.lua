-- For tools/live/tour_cyberpunk.py, never for playing: loads the newest save and plays by itself, as a hidden game takes no
-- keys (a mod for Cyber Engine Tweaks). Each step goes to report.txt with what it measured; `look` asks for a picture.
-- (its Lua has no coroutines: the steps are a queue, each part with the seconds to wait before it)
local asked, begun, queue = false, false, {}
local frames, longest, slow = 0, 0, 0
local streams = false -- (tour_cyberpunk.py turns this on: only the fast flight over the city)
local goes_on = false -- (and this one with `minutes=`: the save just made is loaded at the end, and all begins again)
local only_loads = false -- (and this one with `loads`: nothing but loading the first save, again and again)
local home = nil -- where the first round began: the next ones begin there too, not where the one before ended
local flight = nil -- the way that is flown now: from, to, metres done, what
local pictures = nil -- when each picture of the flight came, in seconds (`frames.py`: a plugin that hooks the game's own way of showing them
-- and one of a list's went in circles)

local function say(text)
	local file = io.open('report.txt', 'a')
	file:write(text .. '\n')
	file:close()
end

-- What comes next in the step that runs now, `seconds` after what was put in before it.
local current, place = nil, 1
local function after(seconds, act)
	table.insert(queue, place, { step = current, seconds = seconds, act = act })
	place = place + 1
end

local function look(seconds, what)
	after(seconds, function() say('look ' .. what) end)
	after(4, function() end)
end

local function player()
	return Game.GetPlayer()
end

local function apart(from, to)
	return math.sqrt((from.x - to.x) ^ 2 + (from.y - to.y) ^ 2)
end

-- Off the bike or out of the car the save was made in: nobody can be pushed in there.
local function dismount()
	if not Game.GetMountedVehicle(player()) then
		return
	end
	local mounting, off = Game.GetMountingFacility(), UnmountingRequest.new()
	off.lowLevelMountingInfo = mounting:GetMountingInfoSingleWithObjects(player())
	off.mountData = MountEventData.new()
	off.mountData.isInstant = true
	mounting:Unmount(off)
	after(3, function()
		if Game.GetMountedVehicle(player()) then
			error('still in the vehicle')
		end
		say('left the vehicle')
	end)
end

-- Pushes the player forward, as the game does for a dash: `strength` for each push, for three seconds.
local function run(strength, what)
	local from, furthest
	after(1, function() from, furthest = player():GetWorldPosition(), 0 end)
	for _ = 1, 15 do
		after(0.2, function()
			furthest = math.max(furthest, apart(from, player():GetWorldPosition()))
			local ahead, push = player():GetWorldForward(), PSMImpulse.new()
			push.id = 'impulse'
			push.impulse = Vector4.new(ahead.x * strength, ahead.y * strength, 0.5, 0)
			player():QueueEvent(push)
		end)
	end
	after(0.2, function()
		furthest = math.max(furthest, apart(from, player():GetWorldPosition()))
		say(string.format('%s: %.1f m in 3 s', what, furthest))
		if furthest < 1 then
			error('the player did not move')
		end
	end)
end

local function go(x, y, z, turned, what)
	after(0, function()
		frames, longest, slow = 0, 0, 0
		Game.GetTeleportationFacility():Teleport(player(), Vector4.new(x, y, z, 1), EulerAngles.new(0, 0, turned))
	end)
	after(8, function()
		local at = player():GetWorldPosition()
		say(string.format('%s: at %.0f, %.0f, %.0f; %d frames, the longest %.0f ms, %d over 100 ms', what, at.x, at.y, at.z, frames, longest * 1000, slow))
	end)
	look(0, what)
end

local function somebody()
	local ahead, at = player():GetWorldForward(), player():GetWorldPosition()
	local spec, who = DynamicEntitySpec.new(), 'Character.q000_vs_animals_grunt1_melee1'
	spec.recordID = TweakDB:GetRecord(who) and who or 'Character.Judy'
	spec.position = Vector4.new(at.x + ahead.x * 3, at.y + ahead.y * 3, at.z, 1)
	spec.orientation = EulerAngles.new(0, 0, player():GetWorldYaw() + 180):ToQuat()
	spec.alwaysSpawned = true
	spec.tags = { 'StromaTour' }
	local id, npc = Game.GetDynamicEntitySystem():CreateEntity(spec), nil
	after(5, function()
		npc = Game.FindEntityByID(id)
		if not npc then
			error('nobody came')
		end
		say('somebody is there')
	end)
	look(0, 'somebody')
	after(0, function() npc:Kill(player(), false, false) end)
	after(2, function()
		say('beaten: ' .. tostring(npc:IsDead()))
		Game.GetDynamicEntitySystem():DeleteTagged('StromaTour')
	end)
end

local function drive()
	say('own vehicle comes: ' .. tostring(Game.GetVehicleSystem():SpawnActivePlayerVehicle()))
	look(6, 'vehicle')
end

-- Straight over the city, through whatever stands in the way and far faster than any car, so that the game has to load all the time.
-- `onUpdate` moves the player a little with each picture.
local function fly(from, to, what)
	local turned = math.deg(math.atan2(from.x - to.x, to.y - from.y))
	after(0, function() Game.GetTeleportationFacility():Teleport(player(), from, EulerAngles.new(0, 0, turned)) end)
	after(10, function()
		say('stream ' .. what .. ' begins')
		flight, pictures = { from = from, to = to, done = 0, turned = turned }, {}
	end)
	local function wait(left)
		after(1, function()
			local at = player():GetWorldPosition()
			say(string.format('at %.0f, %.0f, %.0f', at.x, at.y, at.z))
			if flight and left > 0 then
				wait(left - 1)
				return
			end
			flight = nil
			local file = io.open('pictures-' .. what .. '.txt', 'w')
			file:write(table.concat(pictures, '\n'))
			file:close()
			pictures = nil
			say('stream ' .. what .. ' ends')
			say(string.format('%s: %.0f m from its end', what, apart(at, to)))
			if apart(at, to) > 50 then
				error('the flight did not get there')
			end
			look(4, what)
		end)
	end
	wait(90)
end

local function fly_on(seconds)
	local whole = apart(flight.from, flight.to)
	flight.done = math.min(whole, flight.done + math.min(seconds, 0.25) * 150)
	local share = flight.done / whole
	local at = Vector4.new(flight.from.x + (flight.to.x - flight.from.x) * share, flight.from.y + (flight.to.y - flight.from.y) * share,
		flight.from.z, 1)
	Game.GetTeleportationFacility():Teleport(player(), at, EulerAngles.new(0, 0, flight.turned))
	if share >= 1 then
		flight = nil
	end
end

local function skies()
	local time, weather = Game.GetTimeSystem(), Game.GetWeatherSystem()
	time:SetGameTimeByHMS(12, 0, 0)
	weather:SetWeather('24h_weather_rain', 1, 0)
	look(5, 'rain')
	after(0, function() time:SetGameTimeByHMS(0, 0, 0) end)
	look(3, 'night')
	after(0, function() weather:ResetWeather(true) end)
end

local function save(tries)
	if not Game.IsSavingLocked() then
		Game.GetSystemRequestsHandler():ManualSave('Stroma Tour')
		say('saves')
		after(6, function() end)
	elseif tries < 12 then
		after(5, function() save(tries + 1) end)
	else
		error('saving stays locked')
	end
end

local function play()
	local function step(name, seconds, act)
		table.insert(queue, { step = name, seconds = seconds, act = act })
	end
	if only_loads then
		step('load', 5, function()
			say('round done')
			begun = false
			Game.GetSystemRequestsHandler():LoadLastCheckpoint(true)
		end)
		return
	end
	step('start', 10, function()
		say('in the world')
		Game.GetGodModeSystem():AddGodMode(player():GetEntityID(), gameGodModeType.Invulnerable, 'StromaTour')
		Game.GetTimeSystem():SetGameTimeByHMS(12, 0, 0)
		look(3, 'start')
	end)
	step('dismount', 0, dismount)
	step('home', 1, function()
		if home then
			Game.GetTeleportationFacility():Teleport(player(), home.at, home.turned)
			after(8, function() end)
		else
			home = { at = player():GetWorldPosition(), turned = EulerAngles.new(0, 0, player():GetWorldYaw()) }
		end
	end)
	if streams then
		-- (from the harbour in the north to the coast in the south, and the same way back)
		local north, south = Vector4.new(-1300, 3000, 90, 1), Vector4.new(-1300, -2600, 90, 1)
		step('there', 0, function() fly(north, south, 'there') end)
		step('back', 0, function() fly(south, north, 'back') end)
		step('end', 0, function() say('done') end)
		return
	end
	step('run', 0, function() run(3, 'slow') run(8, 'fast') run(20, 'very fast') end)
	step('somebody', 0, somebody)
	step('drive', 0, drive)
	step('travel', 0, function()
		go(-1442, 140, 20, 0, 'Arasaka lobby')
		go(-1210, 1560, 24, 90, 'Kabuki')
		go(-1790, -480, 10, 180, 'The Glen')
		go(1700, -760, 60, 270, 'Red Peaks')
	end)
	step('skies', 0, skies)
	step('save', 2, function() save(1) end)
	step('end', 0, function()
		if goes_on then
			say('round done')
			begun = false
			Game.GetSystemRequestsHandler():LoadLastCheckpoint(true)
			return
		end
		say('done')
	end)
end

registerForEvent('onInit', function()
	say('ready')
	Observe('SingleplayerMenuGameController', 'OnSavesForLoadReady', function(menu)
		if asked then
			return
		end
		asked = true
		if not Game.GetUISystem():GetIsEulaAccepted() then
			say('the user agreement is open') -- (the player's to read and accept: nothing goes past it)
			return
		end
		say('loads')
		menu:GetSystemRequestsHandler():LoadLastCheckpoint(false)
	end)
	Observe('PlayerPuppet', 'OnGameAttached', function(who)
		if not begun and not who:IsReplacer() and not Game.GetSystemRequestsHandler():IsPreGame() then
			begun = true
			play()
		end
	end)
end)

registerForEvent('onUpdate', function(seconds)
	frames, longest = frames + 1, math.max(longest, seconds)
	slow = slow + (seconds > 0.1 and 1 or 0)
	if pictures then
		table.insert(pictures, string.format('%.3f', os.clock()))
	end
	if flight then
		fly_on(seconds)
	end
	local next = queue[1]
	if not next then
		return
	end
	next.seconds = next.seconds - seconds
	if next.seconds > 0 then
		return
	end
	table.remove(queue, 1)
	current, place = next.step, 1
	local fine, why = pcall(next.act)
	if not fine then
		say('FAILED ' .. next.step .. ': ' .. tostring(why))
		-- (the rest of that step goes, the others go on)
		while queue[1] and queue[1].step == next.step do
			table.remove(queue, 1)
		end
	end
end)
