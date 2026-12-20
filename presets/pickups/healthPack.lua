-- @name Health Pack
-- @category Pickups
-- @about Heals the player (raises player.health, never above player.maxHealth).
-- @needs a player object (named or tagged "player")
--
-- How to use: attach to a small box. If the player has no health yet it starts at maxHealth.
-- Works with the Health component (it calls player:heal) or with a plain player.health number.

local HealthPack = {}

-- settings (change these)
HealthPack.amount = 25
HealthPack.maxHealth = 100     -- used when the player has no maxHealth of its own
HealthPack.onlyWhenHurt = true -- stay on the floor if the player is already full

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function HealthPack:init()
  self.baseY = self.y
  self.t = 0
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- dt (delta time) is the seconds since the last frame, keeping movement smooth at any frame rate.
function HealthPack:update(dt)
  self.t = self.t + dt
  self.ry = self.ry + 60 * dt
  self.y = self.baseY + math.sin(self.t * 2) * 0.1
end

-- onEnter runs automatically when another object enters this trigger zone.
function HealthPack:onEnter(player)
  if self.used or not isPlayer(player) then return end
  local maxHealth = player.maxHealth or self.maxHealth
  local currentHealth = player.health or maxHealth
  if self.onlyWhenHurt and currentHealth >= maxHealth then return end
  self.used = true
  if type(player.heal) == "function" then
    player:heal(self.amount)
  else
    player.health = math.min(currentHealth + self.amount, maxHealth)
  end
  synth("powerup") -- plays a built-in sound effect
  self:destroy()
end

return HealthPack
