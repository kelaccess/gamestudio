-- A glowing orb that circles the crystal. main.lua sets phase, radius and speed after spawning.
local Orb = {}

function Orb:init()
  self.t = 0
end

function Orb:update(dt)
  self.t = self.t + dt * (self.speed or 1)
  local a = self.t + (self.phase or 0)
  local r = self.radius or 6
  self.x = math.cos(a) * r
  self.z = math.sin(a) * r
  self.y = 6 + math.sin(self.t * 2 + (self.phase or 0)) * 2
end

return Orb
