-- An object script. Attach it to an object in the Inspector (Script field)
-- or with spawn("cube", { script = "scripts/this_file.lua" }).
-- `self` is the object: self.x, self.ry, self.color ... plus any fields you add.
local S = {}

function S:init()
  self.speed = 90
end

function S:update(dt)
  self.ry = self.ry + self.speed * dt
end

return S
