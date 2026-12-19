-- Kinematic lift: physics bodies standing on it get carried up and down.
local Lift = {}

function Lift:init()
  self.base = self.y
  self.t = 0
end

function Lift:update(dt)
  self.t = self.t + dt
  self.y = self.base + (1 - math.cos(self.t * 0.7)) * 3
end

return Lift
