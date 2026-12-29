-- The helper of savelab.py for Cyberpunk 2077 (a mod for Cyber Engine Tweaks): loads the newest save from the main menu, writes
-- to report.txt what is there of the made-up mod "Stroma Lab Things", and has the game save.
local give = 0
local item = 'Items.StromaLabThing'
local wait, asked, looked, tries = nil, false, false, 0

local function say(text)
	local file = io.open('report.txt', 'a')
	file:write(text .. '\n')
	file:close()
end

local function look()
	local player, id = Game.GetPlayer(), ItemID.FromTDBID(item)
	local things = Game.GetTransactionSystem()
	if give > 0 then
		things:GiveItem(player, id, give)
	end
	local keeper = Game.GetScriptableSystemsContainer():Get('StromaLabKeeper')
	local remembers = keeper and keeper:Next() or 'nothing'
	say('items ' .. things:GetItemQuantity(player, id) .. ', the script remembers ' .. tostring(remembers))
end

-- Why the game doesn't let the player save now; nil when it does.
local function locked()
	local is, locks = Game.IsSavingLocked()
	if not is then
		return nil
	end
	local reasons = {}
	for _, lock in ipairs(locks or {}) do
		table.insert(reasons, tostring(lock.reason))
	end
	return 'saving is locked: ' .. table.concat(reasons, ', ')
end

registerForEvent('onInit', function()
	say('ready')
	Observe('SingleplayerMenuGameController', 'OnSavesForLoadReady', function(menu)
		if not asked then
			asked = true
			if not Game.GetUISystem():GetIsEulaAccepted() then
				say('the user agreement is open') -- (the player's to read and accept: nothing goes past it)
				return
			end
			say('loads')
			menu:GetSystemRequestsHandler():LoadLastCheckpoint(false)
		end
	end)
	Observe('PlayerPuppet', 'OnGameAttached', function(player)
		if not player:IsReplacer() and not Game.GetSystemRequestsHandler():IsPreGame() then
			wait = 15 -- (seconds in the world, for what mods do once it is loaded)
		end
	end)
end)

registerForEvent('onUpdate', function(seconds)
	if not wait then
		return
	end
	wait = wait - seconds
	if wait <= 0 then
		if not looked then
			looked = true
			look()
		end
		local why = locked()
		tries = tries + 1
		if why and tries < 20 then
			if tries % 5 == 1 then
				say(why)
			end
			wait = 5
			return
		end
		wait = nil
		say('saves: ' .. tostring(pcall(function() Game.GetSystemRequestsHandler():ManualSave('Stroma Save Lab') end)))
	end
end)
