-- @name Ammo Box
-- @category Pickups
-- @about Gives the player ammo (raises player.ammo, up to player.maxAmmo).
-- @needs a player object (named or tagged "player")
--
-- How to use: attach to a small box. Your shooting script can read and lower player.ammo.

local AmmoBox = {}

-- settings (change these)
AmmoBox.amount = 10
AmmoBox.maxAmmo = 99   -- used when the player has no maxAmmo of its own

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function AmmoBox:init()
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- dt (delta time) is the seconds since the last frame, keeping movement smooth at any frame rate.
function AmmoBox:update(dt)
  self.ry = self.ry + 45 * dt
end

-- onEnter runs automatically when another object enters this trigger zone.
function AmmoBox:onEnter(player)
  if self.used or not isPlayer(player) then return end
  local maxAmmo = player.maxAmmo or self.maxAmmo
  local currentAmmo = player.ammo or 0
  if currentAmmo >= maxAmmo then return end -- full: leave the box for later
  self.used = true
  player.ammo = math.min(currentAmmo + self.amount, maxAmmo)
  synth("blip") -- plays a built-in sound effect
  self:destroy()
end

return AmmoBox
