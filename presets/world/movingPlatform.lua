-- @name Moving platform
-- @category World
-- @about Slides back and forth between two points and carries whatever stands on it.
-- @needs nothing (it gives itself a kinematic body)
--
-- How to use: attach to a flat box. It moves from where you placed it to a
-- point `distance` away in the direction below, then back again.

local MovingPlatform = {}

-- settings (change these)
MovingPlatform.distance = 6          -- how far it travels
MovingPlatform.speed = 0.5           -- trips per second (roughly)
MovingPlatform.dirX = 1              -- direction to travel (x, y, z)
MovingPlatform.dirY = 0
MovingPlatform.dirZ = 0
MovingPlatform.pauseAtEnds = 0.5     -- seconds to wait at each end

function MovingPlatform:init()
  self:body("kinematic")
  self.startX, self.startY, self.startZ = self.x, self.y, self.z
  local length = math.sqrt(self.dirX ^ 2 + self.dirY ^ 2 + self.dirZ ^ 2)
  if length == 0 then length = 1 end
  -- Scale the direction vector to length 1 so distance means exact world units
  self.dirUnitX, self.dirUnitY, self.dirUnitZ = self.dirX / length, self.dirY / length, self.dirZ / length
  self.progress, self.heading, self.wait = 0, 1, 0
end

function MovingPlatform:update(dt)
  -- dt is the seconds since the last frame
  if self.wait > 0 then
    self.wait = self.wait - dt
    return
  end
  self.progress = self.progress + self.heading * self.speed * dt
  if self.progress >= 1 or self.progress <= 0 then
    self.progress = clamp(self.progress, 0, 1)
    self.heading = -self.heading
    self.wait = self.pauseAtEnds
  end
  -- Ease in and out using cosine so the platform slows gently at each end
  local easedProgress = (1 - math.cos(self.progress * math.pi)) / 2
  local travel = easedProgress * self.distance
  local oldX, oldY, oldZ = self.x, self.y, self.z
  self.x = self.startX + self.dirUnitX * travel
  self.y = self.startY + self.dirUnitY * travel
  self.z = self.startZ + self.dirUnitZ * travel

  -- Carry riders: anything touching the platform from above moves with it
  -- (going up, the platform already pushes them, so only follow it down)
  local moveX, moveY, moveZ = self.x - oldX, math.min(self.y - oldY, 0), self.z - oldZ
  for _, other in ipairs(self:touching()) do
    local _, otherY = other:worldPos()
    if otherY > self.y then other:move(moveX, moveY, moveZ) end
  end
end

return MovingPlatform
