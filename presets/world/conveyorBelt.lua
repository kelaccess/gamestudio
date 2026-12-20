-- @name Conveyor belt
-- @category World
-- @about Carries anything resting on it along the direction the belt faces.
-- @needs nothing (it gives itself a static body)
--
-- How to use: attach to a long flat box and rotate it (Y) so its front (-Z)
-- points where things should go. Use a negative speed to run it backwards.

local ConveyorBelt = {}

-- settings (change these)
ConveyorBelt.speed = 3          -- units per second
ConveyorBelt.stripes = true     -- give it a grid texture so it reads as a belt

function ConveyorBelt:init()
  self:body("static")
  if self.stripes then
    self.texture = "grid"
    self.tile = math.max(1, self.sz)
  end
end

function ConveyorBelt:update(dt)
  -- forward() returns the unit direction vector this object is facing
  local forwardX, _, forwardZ = self:forward()
  -- Multiply by dt (seconds since last frame) so belt speed stays constant
  local step = self.speed * dt
  for _, other in ipairs(self:touching()) do
    local _, otherY = other:worldPos()
    if otherY > self.y then other:move(forwardX * step, 0, forwardZ * step) end
  end
end

return ConveyorBelt
