-- @name Pendulum
-- @category World
-- @about [Beta, untested] Swings back and forth like a pendulum or a swinging axe.
-- @needs nothing (put the pivot at the top: parent the blade to an empty at the hinge)
--
-- How to use: attach to the object that should swing (or to an empty with the
-- blade as its child, so it swings around the hinge). Change the settings below.

local Pendulum = {}

-- settings (change these)
Pendulum.angle = 45    -- how far it swings to each side, in degrees
Pendulum.speed = 1.5   -- swings per second (roughly)
Pendulum.axis = "z"    -- "x" or "z": which way it swings

function Pendulum:init()
  self.t = 0
  self.startRx, self.startRz = self.rx, self.rz
end

-- dt (delta time) is the seconds since the last frame, keeping movement smooth at any frame rate.
function Pendulum:update(dt)
  self.t = self.t + dt
  local swing = math.sin(self.t * self.speed * math.pi) * self.angle
  if self.axis == "x" then
    self.rx = self.startRx + swing
  else
    self.rz = self.startRz + swing
  end
end

return Pendulum
