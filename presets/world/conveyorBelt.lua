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
  local fx, _, fz = self:forward()
  local step = self.speed * dt
  for _, other in ipairs(self:touching()) do
    local _, oy = other:worldPos()
    if oy > self.y then other:move(fx * step, 0, fz * step) end
  end
end

return ConveyorBelt
