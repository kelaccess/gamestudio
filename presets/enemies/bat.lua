-- @name Bat
-- @category Enemies
-- @about Flutters around its roost, swoops at the player in a wavy line, then backs off.
-- @needs nothing (flies by itself; no body)
--
-- How to use: attach to a small object placed in the air. Change the settings below.

local Bat = {}

-- settings (change these)
Bat.sightRange = 10     -- swoops at the player inside this distance
Bat.speed = 4           -- flying speed
Bat.waveHeight = 0.6    -- how far it bobs up and down
Bat.waveSpeed = 6       -- how fast it bobs
Bat.retreatTime = 1.2   -- seconds it backs off after a bite
Bat.power = 1
Bat.health = 1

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

function Bat:init()
  self.homeX, self.homeY, self.homeZ = self.x, self.y, self.z
  self.cruiseY = self.y        -- height without the bobbing
  self.elapsedTime = rnd(6)
  self.retreatTimer = 0
end

-- Flies toward a point; returns the distance that was left.
-- dt is the seconds passed since the last frame.
local function flyToward(self, targetX, targetY, targetZ, speed, dt)
  local dirX = targetX - self.x
  local dirY = targetY - self.cruiseY
  local dirZ = targetZ - self.z
  local distance = math.sqrt(dirX * dirX + dirY * dirY + dirZ * dirZ)
  if distance > 0.05 then
    local step = math.min(speed * dt, distance)
    self.x = self.x + dirX / distance * step
    self.cruiseY = self.cruiseY + dirY / distance * step
    self.z = self.z + dirZ / distance * step
    -- lookAt() rotates this object to face the target point
    self:lookAt(targetX, self.y, targetZ)
  end
  return distance
end

function Bat:update(dt)
  self.elapsedTime = self.elapsedTime + dt
  self.retreatTimer = math.max(0, self.retreatTimer - dt)
  local player = findPlayer()

  if player and self.retreatTimer > 0 then
    -- worldPos() gives the player's actual position in the 3D scene
    local playerX, playerY, playerZ = player:worldPos()
    flyToward(self, self.x * 2 - playerX, playerY + 3, self.z * 2 - playerZ, self.speed * 0.7, dt)
  -- dist() measures straight-line distance in metres to another object
  elseif player and self:dist(player) < self.sightRange then
    local playerX, playerY, playerZ = player:worldPos()
    if flyToward(self, playerX, playerY + 0.3, playerZ, self.speed, dt) < 0.9 then
      hurt(player, self.power, self)
      synth("hit")
      self.retreatTimer = self.retreatTime
    end
  else
    -- lazy circles around the roost
    local orbitX = self.homeX + math.cos(self.elapsedTime) * 1.5
    local orbitZ = self.homeZ + math.sin(self.elapsedTime) * 1.5
    flyToward(self, orbitX, self.homeY, orbitZ, self.speed * 0.5, dt)
  end

  self.y = self.cruiseY + math.sin(self.elapsedTime * self.waveSpeed) * self.waveHeight
  self.rz = math.sin(self.elapsedTime * 30) * 20   -- wing flap wobble
end

-- damage() is the standard function other scripts call to hurt this enemy
function Bat:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    synth("hit")
    self:destroy()
  end
end

return Bat
