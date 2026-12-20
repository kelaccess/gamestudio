-- @name Wind zone
-- @category World
-- @about An invisible area that blows every physics body inside it in one direction.
-- @needs nothing (it turns itself into an invisible trigger zone)
--
-- How to use: attach to a box and stretch it over the windy area.
-- Point the wind straight up (windY) to make an updraft.

local WindZone = {}

-- settings (change these)
WindZone.windX = 0           -- wind direction and strength (units per second, per second)
WindZone.windY = 40          -- 20 cancels normal gravity, more lifts things up
WindZone.windZ = 0
WindZone.maxSpeed = 10       -- bodies are never blown faster than this
WindZone.gusts = true        -- strength rises and falls a little
WindZone.showZone = false    -- true = keep the box visible (handy while testing)

function WindZone:init()
  self:body("static", { sensor = true })
  self.visible = self.showZone
  self.gustTime = 0
end

-- speeds up v by a, but never past the limit in a's direction
local function blow(v, a, limit)
  if a > 0 then return math.max(v, math.min(v + a, limit)) end
  if a < 0 then return math.min(v, math.max(v + a, -limit)) end
  return v
end

function WindZone:update(dt)
  self.gustTime = self.gustTime + dt
  local k = dt
  if self.gusts then k = k * (0.85 + 0.15 * math.sin(self.gustTime * 2.3)) end
  for _, other in ipairs(self:touching()) do
    local vx, vy, vz = other:vel()
    other:setVel(blow(vx, self.windX * k, self.maxSpeed),
                 blow(vy, self.windY * k, self.maxSpeed),
                 blow(vz, self.windZ * k, self.maxSpeed))
  end
end

return WindZone
