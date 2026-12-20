-- @name Chaser
-- @category Enemies
-- @about Waits until the player comes close, then runs after them and hurts on contact.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to an enemy object. It gives up when the player gets far
-- away and walks back home. Change the settings below.

local Chaser = {}

-- settings (change these)
Chaser.sightRange = 8     -- starts chasing inside this distance
Chaser.loseRange = 14     -- gives up beyond this distance
Chaser.speed = 3          -- metres per second
Chaser.touchRange = 1.2   -- how close counts as a hit
Chaser.power = 1          -- damage per hit
Chaser.hitCooldown = 1    -- seconds between hits
Chaser.health = 3

local function findPlayer()
  return find("player") or findAll("player")[1]
end

local function hurt(target, amount, from)
  if not target or not target.alive then return end
  if target.damage then
    target:damage(amount, from)
  elseif target == findPlayer() then
    target.health = (target.health or 3) - amount
  end
end

-- Walks toward a point on the ground; returns the distance left.
local function stepToward(self, tx, tz, dt)
  local dx, dz = tx - self.x, tz - self.z
  local d = math.sqrt(dx * dx + dz * dz)
  if d < 0.05 then return d end
  local step = math.min(self.speed * dt, d)
  self.x = self.x + dx / d * step
  self.z = self.z + dz / d * step
  self:lookAt(tx, self.y, tz)
  return d
end

function Chaser:init()
  self.homeX, self.homeZ = self.x, self.z
  self.chasing = false
  self.cooldown = 0
end

function Chaser:update(dt)
  self.cooldown = math.max(0, self.cooldown - dt)
  local p = findPlayer()
  local d = p and self:dist(p) or math.huge
  if d < self.sightRange or self.alerted then
    self.chasing = true
    self.alerted = false
  elseif d > self.loseRange then
    self.chasing = false
  end

  if self.chasing and p then
    local px, _, pz = p:worldPos()
    if d > self.touchRange * 0.8 then stepToward(self, px, pz, dt) end
    if d < self.touchRange and self.cooldown <= 0 then
      hurt(p, self.power, self)
      synth("hit")
      self.cooldown = self.hitCooldown
    end
  else
    stepToward(self, self.homeX, self.homeZ, dt)
  end
end

function Chaser:damage(amount, from)
  self.health = self.health - amount
  self.chasing = true
  if self.health <= 0 then
    synth("explode")
    self:destroy()
  end
end

return Chaser
