-- @name Patrol
-- @category Enemies
-- @about Walks back and forth between its start and a point a few metres away.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to an enemy object. It walks along the x or z axis,
-- waits a moment at each end and walks back. Bumps into the player hurt them.
-- Change the settings below.

local Patrol = {}

-- settings (change these)
Patrol.distance = 4      -- metres between the two end points
Patrol.speed = 2         -- metres per second
Patrol.waitTime = 0.5    -- pause at each end (seconds)
Patrol.axis = "x"        -- "x" or "z": which way to walk
Patrol.power = 1         -- damage when it bumps into the player
Patrol.health = 3

local function findPlayer()
  return find("player") or findAll("player")[1]
end

function Patrol:init()
  self.startX, self.startZ = self.x, self.z
  self.progress = 0      -- 0 = at the start, 1 = at the far end
  self.heading = 1
  self.waiting = 0
  self.hitCooldown = 0
end

function Patrol:update(dt)
  self.hitCooldown = math.max(0, self.hitCooldown - dt)
  local p = findPlayer()
  if p and self.hitCooldown <= 0 and self:dist(p) < 1.2 then
    if p.damage then p:damage(self.power, self) else p.health = (p.health or 3) - self.power end
    self.hitCooldown = 1
  end

  if self.waiting > 0 then
    self.waiting = self.waiting - dt
    return
  end
  self.progress = self.progress + self.heading * self.speed * dt / math.max(self.distance, 0.01)
  if self.progress >= 1 or self.progress <= 0 then
    self.progress = clamp(self.progress, 0, 1)
    self.heading = -self.heading
    self.waiting = self.waitTime
  end

  local offset = self.progress * self.distance
  local nx, nz = self.startX, self.startZ
  local fx, fz = 0, 0
  if self.axis == "z" then nz, fz = nz + offset, self.heading else nx, fx = nx + offset, self.heading end
  self.x, self.z = nx, nz
  self:lookAt(nx + fx, self.y, nz + fz)
end

function Patrol:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    synth("explode")
    self:destroy()
  end
end

return Patrol
