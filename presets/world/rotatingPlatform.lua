-- @name Rotating platform
-- @category World
-- @about A turntable that spins around its centre and turns whatever rides on it.
-- @needs nothing (it gives itself a kinematic body)
--
-- How to use: attach to a flat cylinder or box. Riders are carried around
-- the circle; set turnRiders to false so they keep facing the same way.

local RotatingPlatform = {}

-- settings (change these)
RotatingPlatform.spinSpeed = 45    -- degrees per second (negative = other way)
RotatingPlatform.turnRiders = true -- riders also turn to face along with it

function RotatingPlatform:init()
  self:body("kinematic")
end

function RotatingPlatform:update(dt)
  local step = self.spinSpeed * dt
  self.ry = self.ry + step

  -- swing every rider around the centre by the same angle
  local a = math.rad(step)
  local c, s = math.cos(a), math.sin(a)
  local cx, cy, cz = self:worldPos()
  for _, other in ipairs(self:touching()) do
    local ox, oy, oz = other:worldPos()
    if oy > cy then
      local rx, rz = ox - cx, oz - cz
      other:move(rx * c + rz * s - rx, 0, -rx * s + rz * c - rz)
      if self.turnRiders then other.ry = other.ry + step end
    end
  end
end

return RotatingPlatform
