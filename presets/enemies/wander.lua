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
  local randomAngle = rnd(math.pi * 2)
  local randomDist = rnd(self.radius)
  self.targetX = self.homeX + math.cos(randomAngle) * randomDist
  self.targetZ = self.homeZ + math.sin(randomAngle) * randomDist
end

-- dt is the seconds passed since the last frame
function Wander:update(dt)
  if self.wait > 0 then
    self.wait = self.wait - dt
    if self.wait <= 0 then pickTarget(self) end
    return
  end

  local dirX, dirZ = self.targetX - self.x, self.targetZ - self.z
  local distance = math.sqrt(dirX * dirX + dirZ * dirZ)
  if distance < 0.1 then
    self.wait = rnd(self.maxWait)
    return
  end
  dirX, dirZ = dirX / distance, dirZ / distance

  -- something in the way? stop and think again
  -- worldPos() gives this object's actual position in the 3D scene
  local posX, posY, posZ = self:worldPos()
  -- raycast() checks if there is a wall within 1 metre ahead
  local hit = raycast(posX, posY, posZ, dirX, 0, dirZ, 1)
  if hit and hit ~= self then
    self.wait = 0.3
    return
  end

  local step = math.min(self.speed * dt, distance)
  self.x = self.x + dirX * step
  self.z = self.z + dirZ * step
  -- lookAt() rotates this object to face the way it is walking
  self:lookAt(self.x + dirX, self.y, self.z + dirZ)
end

-- damage() is the standard function other scripts call to hurt this enemy
function Wander:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    synth("explode")
    self:destroy()
  end
end

return Wander
