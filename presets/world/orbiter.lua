-- @name Orbiter
-- @category Effects
-- @about Flies in a circle around the spot where it started (or around another object).
-- @needs nothing
--
-- How to use: attach to a small object. Set centerOn to an object's name to
-- circle that object instead, e.g. "crystal" or "player".

local Orbiter = {}

-- settings (change these)
Orbiter.radius = 3        -- size of the circle
Orbiter.speed = 1         -- higher = faster (1 = one lap about every 6 seconds)
Orbiter.wobble = 0.5      -- up and down movement while circling
Orbiter.centerOn = ""     -- name of an object to circle ("" = the starting point)

function Orbiter:init()
  self.homeX, self.homeY, self.homeZ = self.x, self.y, self.z
  self.angle = rnd(6.28)
end

function Orbiter:update(dt)
  -- dt is the seconds since the last frame
  self.angle = self.angle + self.speed * dt
  local centerX, centerY, centerZ = self.homeX, self.homeY, self.homeZ
  if self.centerOn ~= "" then
    local centerObj = find(self.centerOn)
    if centerObj then centerX, centerY, centerZ = centerObj:worldPos() end
  end
  -- cos and sin trace a smooth circle on X and Z; sin * 2 adds an up-and-down wobble
  self.x = centerX + math.cos(self.angle) * self.radius
  self.z = centerZ + math.sin(self.angle) * self.radius
  self.y = centerY + math.sin(self.angle * 2) * self.wobble
end

return Orbiter
