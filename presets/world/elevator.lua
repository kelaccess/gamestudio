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
    local _, oy = other:worldPos()
    local match = self.onlyFor == "" or other.name == self.onlyFor or other.tag == self.onlyFor
    if match and oy > self.y then return true end
  end
  return false
end

function Elevator:update(dt)
  local target = self.bottomY
  if self:hasRider() then
    self.emptyTimer = 0
    target = self.bottomY + self.height
  else
    self.emptyTimer = self.emptyTimer + dt
    if self.emptyTimer < self.waitAtTop and self.y > self.bottomY then
      target = self.y   -- hold still for a moment
    end
  end
  local newY = approach(self.y, target, self.speed * dt)
  local moving = newY ~= self.y
  if moving and not self.wasMoving then synth({ wave = "tri", freq = 180, dur = 0.12, vol = 0.2 }) end
  self.wasMoving = moving
  self.y = newY
end

return Elevator
