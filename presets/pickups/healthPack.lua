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

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

function HealthPack:init()
  self.baseY = self.y
  self.t = 0
  self:body("static", { sensor = true })
end

function HealthPack:update(dt)
  self.t = self.t + dt
  self.ry = self.ry + 60 * dt
  self.y = self.baseY + math.sin(self.t * 2) * 0.1
end

function HealthPack:onEnter(p)
  if self.used or not isPlayer(p) then return end
  local maxHp = p.maxHealth or self.maxHealth
  local hp = p.health or maxHp
  if self.onlyWhenHurt and hp >= maxHp then return end
  self.used = true
  if type(p.heal) == "function" then
    p:heal(self.amount)
  else
    p.health = math.min(hp + self.amount, maxHp)
  end
  synth("powerup")
  self:destroy()
end

return HealthPack
