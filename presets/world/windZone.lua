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
  -- sensor = true makes this a trigger zone that objects can pass through
  self:body("static", { sensor = true })
  self.visible = self.showZone
  self.gustTime = 0
end

-- Speeds up currentVel by push, without going past maxSpeed in push's direction
local function applyWind(currentVel, push, maxSpeed)
  if push > 0 then return math.max(currentVel, math.min(currentVel + push, maxSpeed)) end
  if push < 0 then return math.min(currentVel, math.max(currentVel + push, -maxSpeed)) end
  return currentVel
end

function WindZone:update(dt)
  -- dt is the seconds since the last frame
  self.gustTime = self.gustTime + dt
  local strengthStep = dt
  -- math.sin makes the wind strength rise and fall gently like gusts
  if self.gusts then strengthStep = strengthStep * (0.85 + 0.15 * math.sin(self.gustTime * 2.3)) end
  for _, other in ipairs(self:touching()) do
    local velX, velY, velZ = other:vel()
    other:setVel(applyWind(velX, self.windX * strengthStep, self.maxSpeed),
                 applyWind(velY, self.windY * strengthStep, self.maxSpeed),
                 applyWind(velZ, self.windZ * strengthStep, self.maxSpeed))
  end
end

return WindZone
