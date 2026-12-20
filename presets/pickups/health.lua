-- @name Health
-- @category Game logic
-- @about Gives an object health: other scripts call obj:damage(n) / obj:heal(n); it dies at 0.
-- @needs nothing
--
-- How to use: attach to an enemy, a crate or the player. A bar shows over its head once hurt.
-- An enemy is destroyed at 0. The player instead loses a life and goes back to the
-- last checkpoint (global respawnPoint) with full health.
-- Example from another script:  local e = find("enemy"); if e and e.damage then e:damage(10) end

local Health = {}

-- settings (change these)
Health.maxHealth = 100
Health.hurtTime = 0.5   -- seconds of safety after a hit
Health.showBar = true

local function isPlayer(o)
  return o.name == "player" or o.tag == "player"
end

function Health:init()
  self.health = self.health or self.maxHealth
  self.safeTimer = 0
  self.baseColor = self.color
end

function Health:damage(n)
  if self.safeTimer > 0 or self.health <= 0 then return end
  self.health = math.max(self.health - (n or 1), 0)
  self.safeTimer = self.hurtTime
  self.color = 0xff3030
  synth("hit")
  if self.health <= 0 then self:die() end
end

function Health:heal(n)
  self.health = math.min(self.health + (n or 1), self.maxHealth)
end

function Health:die()
  if isPlayer(self) then
    if lives then lives = lives - 1 end
    local r = respawnPoint
    if r then
      self:setPos(r.x, r.y, r.z)
      self:setVel(0, 0, 0)
    end
    self.health = self.maxHealth
    synth("lose")
  else
    synth("explode")
    self:destroy()
  end
end

function Health:update(dt)
  if self.safeTimer > 0 then
    self.safeTimer = self.safeTimer - dt
    if self.safeTimer <= 0 then self.color = self.baseColor end
  end
end

function Health:draw()
  if not self.showBar or self.health >= self.maxHealth then return end
  local x, y, z = self:worldPos()
  local sx, sy = worldToScreen(x, y + self.sy * 0.5 + 0.6, z)
  if sx then bar(sx - 15, sy, 30, 4, self.health / self.maxHealth, 11, 8) end
end

return Health
