-- For tools/live/tour_cyberpunk.py, never for playing: loads the newest save and plays by itself, as a hidden game takes no
-- keys (a mod for Cyber Engine Tweaks). Each step goes to report.txt with what it measured; `look` asks for a picture.
local asked, tour, wait = false, nil, nil
local frames, longest, slow = 0, 0, 0

local function say(text)
	local file = io.open('report.txt', 'a')
	file:write(text .. '\n')
	file:close()
end

local function pause(seconds)
	coroutine.yield(seconds)
end

local function look(what)
	say('look ' .. what)
	pause(4)
end

local function player()
	return Game.GetPlayer()
end

local function apart(from, to)
	return math.sqrt((from.x - to.x) ^ 2 + (from.y - to.y) ^ 2)
end

-- Pushes the player forward, as the game does for a dash: `strength` for each push, for three seconds.
local function run(strength, what)
	local from, furthest = player():GetWorldPosition(), 0
	for _ = 1, 15 do
		local ahead, push = player():GetWorldForward(), PSMImpulse.new()
		push.id = 'impulse'
		push.impulse = Vector4.new(ahead.x * strength, ahead.y * strength, 0.5, 0)
		player():QueueEvent(push)
		pause(0.2)
		furthest = math.max(furthest, apart(from, player():GetWorldPosition()))
	end
	say(string.format('%s: %.1f m in 3 s', what, furthest))
end

local function go(x, y, z, turned, what)
	frames, longest, slow = 0, 0, 0
	Game.GetTeleportationFacility():Teleport(player(), Vector4.new(x, y, z, 1), EulerAngles.new(0, 0, turned))
	pause(8)
	local at = player():GetWorldPosition()
	say(string.format('%s: at %.0f, %.0f, %.0f; %d frames, the longest %.0f ms, %d over 100 ms', what, at.x, at.y, at.z, frames, longest * 1000, slow))
	look(what)
end

local function somebody()
	local ahead, at = player():GetWorldForward(), player():GetWorldPosition()
	local spec = DynamicEntitySpec.new()
	spec.recordID = 'Character.q000_vs_animals_grunt1_melee1'
	spec.recordID = TweakDB:GetRecord(spec.recordID) and spec.recordID or 'Character.Judy'
	spec.position = Vector4.new(at.x + ahead.x * 3, at.y + ahead.y * 3, at.z, 1)
	spec.orientation = EulerAngles.new(0, 0, player():GetWorldYaw() + 180):ToQuat()
	spec.alwaysSpawned = true
	spec.tags = { 'StromaTour' }
	local id = Game.GetDynamicEntitySystem():CreateEntity(spec)
	pause(5)
	local npc = Game.FindEntityByID(id)
	say('somebody is there: ' .. tostring(npc ~= nil))
	look('somebody')
	if npc then
		npc:Kill(player(), false, false)
		pause(2)
		say('beaten: ' .. tostring(npc:IsDead()))
	end
	Game.GetDynamicEntitySystem():DeleteTagged('StromaTour')
end

local function drive()
	Game.GetVehicleSystem():SpawnActivePlayerVehicle()
	pause(6)
	local car = Game.GetVehicleSystem()
	say('own vehicle called: ' .. tostring(car ~= nil))
	look('vehicle')
end

local function skies()
	local time, weather = Game.GetTimeSystem(), Game.GetWeatherSystem()
	time:SetGameTimeByHMS(12, 0, 0)
	weather:SetWeather('24h_weather_rain', 1, 0)
	pause(3)
	look('rain')
	time:SetGameTimeByHMS(0, 0, 0)
	pause(3)
	look('night')
	weather:ResetWeather(true)
end

local function save()
	for _ = 1, 12 do
		if not Game.IsSavingLocked() then
			Game.GetSystemRequestsHandler():ManualSave('Stroma Tour')
			say('saves')
			pause(6)
			return
		end
		pause(5)
	end
	say('saving stays locked')
end

local function play()
	say('in the world')
	Game.GetGodModeSystem():AddGodMode(player():GetEntityID(), gameGodModeType.Invulnerable, 'StromaTour')
	Game.GetTimeSystem():SetGameTimeByHMS(12, 0, 0)
	pause(3)
	look('start')
	local steps = {
		{ 'run', function() run(3, 'slow') run(8, 'fast') run(20, 'very fast') end },
		{ 'somebody', somebody },
		{ 'drive', drive },
		{ 'travel', function()
			go(-1442, 140, 20, 0, 'Watson')
			go(-1210, 1560, 24, 90, 'Little China')
			go(-1790, -480, 10, 180, 'City Center')
			go(1700, -760, 60, 270, 'Badlands')
		end },
		{ 'skies', skies },
		{ 'save', save },
	}
	-- (a step that fails says so, and the others go on; a coroutine can't wait inside pcall in every Lua, so each is its own)
	for _, step in ipairs(steps) do
		local one = coroutine.create(step[2])
		while coroutine.status(one) ~= 'dead' do
			local fine, seconds = coroutine.resume(one)
			if not fine then
				say('FAILED ' .. step[1] .. ': ' .. tostring(seconds))
			elseif seconds then
				pause(seconds)
			end
		end
	end
	say('done')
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
		if not tour and not who:IsReplacer() and not Game.GetSystemRequestsHandler():IsPreGame() then
			tour, wait = coroutine.create(play), 10
		end
	end)
end)

registerForEvent('onUpdate', function(seconds)
	frames, longest = frames + 1, math.max(longest, seconds)
	slow = slow + (seconds > 0.1 and 1 or 0)
	if not wait then
		return
	end
	wait = wait - seconds
	if wait <= 0 then
		local fine, next = coroutine.resume(tour)
		if not fine then
			say('FAILED: ' .. tostring(next))
		end
		wait = fine and coroutine.status(tour) ~= 'dead' and next or nil
	end
end)
