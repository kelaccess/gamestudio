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
  self.t = rnd(6)
  self.retreat = 0
end

-- Flies toward a point; returns the distance that was left.
local function flyToward(self, tx, ty, tz, speed, dt)
  local dx, dy, dz = tx - self.x, ty - self.cruiseY, tz - self.z
  local d = math.sqrt(dx * dx + dy * dy + dz * dz)
  if d > 0.05 then
    local step = math.min(speed * dt, d)
    self.x = self.x + dx / d * step
    self.cruiseY = self.cruiseY + dy / d * step
    self.z = self.z + dz / d * step
    self:lookAt(tx, self.y, tz)
  end
  return d
end

function Bat:update(dt)
  self.t = self.t + dt
  self.retreat = math.max(0, self.retreat - dt)
  local p = findPlayer()

  if p and self.retreat > 0 then
    local px, py, pz = p:worldPos()
    flyToward(self, self.x * 2 - px, py + 3, self.z * 2 - pz, self.speed * 0.7, dt)
  elseif p and self:dist(p) < self.sightRange then
    local px, py, pz = p:worldPos()
    if flyToward(self, px, py + 0.3, pz, self.speed, dt) < 0.9 then
      hurt(p, self.power, self)
      synth("hit")
      self.retreat = self.retreatTime
    end
  else
    -- lazy circles around the roost
    flyToward(self, self.homeX + math.cos(self.t) * 1.5, self.homeY, self.homeZ + math.sin(self.t) * 1.5, self.speed * 0.5, dt)
  end

  self.y = self.cruiseY + math.sin(self.t * self.waveSpeed) * self.waveHeight
  self.rz = math.sin(self.t * 30) * 20   -- wing flap wobble
end

function Bat:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    synth("hit")
    self:destroy()
  end
end

return Bat
