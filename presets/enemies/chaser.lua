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
-- dt is the seconds passed since the last frame.
local function stepToward(self, targetX, targetZ, dt)
  local dirX, dirZ = targetX - self.x, targetZ - self.z
  local distance = math.sqrt(dirX * dirX + dirZ * dirZ)
  if distance < 0.05 then return distance end
  local step = math.min(self.speed * dt, distance)
  self.x = self.x + dirX / distance * step
  self.z = self.z + dirZ / distance * step
  -- lookAt() rotates this enemy to face the target point
  self:lookAt(targetX, self.y, targetZ)
  return distance
end

function Chaser:init()
  self.homeX, self.homeZ = self.x, self.z
  self.chasing = false
  self.cooldown = 0
end

function Chaser:update(dt)
  self.cooldown = math.max(0, self.cooldown - dt)
  local player = findPlayer()
  -- dist() measures straight-line distance in metres to another object
  local distance = player and self:dist(player) or math.huge
  if distance < self.sightRange or self.alerted then
    self.chasing = true
    self.alerted = false
  elseif distance > self.loseRange then
    self.chasing = false
  end

  if self.chasing and player then
    local playerX, _, playerZ = player:worldPos()
    if distance > self.touchRange * 0.8 then stepToward(self, playerX, playerZ, dt) end
    if distance < self.touchRange and self.cooldown <= 0 then
      hurt(player, self.power, self)
      synth("hit")
      self.cooldown = self.hitCooldown
    end
  else
    stepToward(self, self.homeX, self.homeZ, dt)
  end
end

-- damage() is the standard function other scripts call to hurt this enemy
function Chaser:damage(amount, from)
  self.health = self.health - amount
  self.chasing = true
  if self.health <= 0 then
    synth("explode")
    self:destroy()
  end
end

return Chaser
