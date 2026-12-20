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

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

function AmmoBox:init()
  self:body("static", { sensor = true })
end

function AmmoBox:update(dt)
  self.ry = self.ry + 45 * dt
end

function AmmoBox:onEnter(p)
  if self.used or not isPlayer(p) then return end
  local maxAmmo = p.maxAmmo or self.maxAmmo
  local ammo = p.ammo or 0
  if ammo >= maxAmmo then return end -- full: leave the box for later
  self.used = true
  p.ammo = math.min(ammo + self.amount, maxAmmo)
  synth("blip")
  self:destroy()
end

return AmmoBox
