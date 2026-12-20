-- @name Wander
-- @category Enemies
-- @about Strolls to random spots around its home, pausing in between, and avoids walls.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to any creature that should mill about. Change the settings below.

local Wander = {}

-- settings (change these)
Wander.radius = 5        -- how far from home it may go
Wander.speed = 1.5       -- metres per second
Wander.maxWait = 2       -- longest pause between walks (seconds)
Wander.health = 2

function Wander:init()
  self.homeX, self.homeZ = self.x, self.z
  self.wait = rnd(self.maxWait)
  self.targetX, self.targetZ = self.x, self.z
end

local function pickTarget(self)
  local a = rnd(math.pi * 2)
  local r = rnd(self.radius)
  self.targetX = self.homeX + math.cos(a) * r
  self.targetZ = self.homeZ + math.sin(a) * r
end

function Wander:update(dt)
  if self.wait > 0 then
    self.wait = self.wait - dt
    if self.wait <= 0 then pickTarget(self) end
    return
  end

  local dx, dz = self.targetX - self.x, self.targetZ - self.z
  local d = math.sqrt(dx * dx + dz * dz)
  if d < 0.1 then
    self.wait = rnd(self.maxWait)
    return
  end
  dx, dz = dx / d, dz / d

  -- something in the way? stop and think again
  local x, y, z = self:worldPos()
  local hit = raycast(x, y, z, dx, 0, dz, 1)
  if hit and hit ~= self then
    self.wait = 0.3
    return
  end

  local step = math.min(self.speed * dt, d)
  self.x = self.x + dx * step
  self.z = self.z + dz * step
  self:lookAt(self.x + dx, self.y, self.z + dz)
end

function Wander:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    synth("explode")
    self:destroy()
  end
end

return Wander
