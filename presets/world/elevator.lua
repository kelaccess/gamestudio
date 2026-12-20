-- @name Elevator
-- @category World
-- @about Rises while something stands on it and sinks back down when it is empty.
-- @needs nothing (it gives itself a kinematic body)
--
-- How to use: attach to a flat box at the bottom of a shaft or wall.

local Elevator = {}

-- settings (change these)
Elevator.height = 6        -- how far up it goes
Elevator.speed = 2.5       -- units per second
Elevator.waitAtTop = 1.5   -- seconds it stays up after you step off
Elevator.onlyFor = ""      -- name or tag that can ride it ("" = anything)

function Elevator:init()
  self:body("kinematic")
  self.bottomY = self.y
  self.emptyTimer = 0
  self.wasMoving = false
end

function Elevator:hasRider()
  for _, other in ipairs(self:touching()) do
    local _, otherY = other:worldPos()
    local matchesFilter = self.onlyFor == "" or other.name == self.onlyFor or other.tag == self.onlyFor
    if matchesFilter and otherY > self.y then return true end
  end
  return false
end

function Elevator:update(dt)
  local targetY = self.bottomY
  if self:hasRider() then
    self.emptyTimer = 0
    targetY = self.bottomY + self.height
  else
    -- dt is the seconds since the last frame
    self.emptyTimer = self.emptyTimer + dt
    if self.emptyTimer < self.waitAtTop and self.y > self.bottomY then
      targetY = self.y   -- hold still for a moment before going back down
    end
  end
  -- approach moves smoothly toward targetY without overshooting it
  local newY = approach(self.y, targetY, self.speed * dt)
  local isMoving = newY ~= self.y
  if isMoving and not self.wasMoving then synth({ wave = "tri", freq = 180, dur = 0.12, vol = 0.2 }) end
  self.wasMoving = isMoving
  self.y = newY
end

return Elevator
