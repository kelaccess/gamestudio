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
  -- dt is the seconds since the last frame
  local turnDegrees = self.spinSpeed * dt
  self.ry = self.ry + turnDegrees

  -- Rotate every rider around the platform center by the same angle (cos/sin 2D rotation)
  local turnRadians = math.rad(turnDegrees)
  local cosAngle, sinAngle = math.cos(turnRadians), math.sin(turnRadians)
  local centerX, centerY, centerZ = self:worldPos()
  for _, other in ipairs(self:touching()) do
    local otherX, otherY, otherZ = other:worldPos()
    if otherY > centerY then
      local relX, relZ = otherX - centerX, otherZ - centerZ
      other:move(relX * cosAngle + relZ * sinAngle - relX, 0, -relX * sinAngle + relZ * cosAngle - relZ)
      if self.turnRiders then other.ry = other.ry + turnDegrees end
    end
  end
end

return RotatingPlatform
