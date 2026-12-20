-- @name Water zone
-- @category World
-- @about A pool of water: bodies inside slow down, float up and make a splash.
-- @needs nothing (it turns itself into a see-through trigger zone)
--
-- How to use: attach to a box and stretch it to fill the pool. The top of the
-- box is the water surface.

local WaterZone = {}

-- settings (change these)
WaterZone.drag = 3            -- how thick the water is (higher = slower movement)
WaterZone.lift = 26           -- upward push (20 = exactly cancels gravity, more = floats)
WaterZone.waterColor = 0x3a7bd5
WaterZone.see = 0.45          -- how see-through the water looks (0 invisible, 1 solid)
WaterZone.splash = true

function WaterZone:init()
  -- sensor = true makes this a trigger zone that objects can pass through
  self:body("static", { sensor = true })
  self.color = self.waterColor
  self.alpha = self.see
  self.visible = self.see > 0
end

function WaterZone:onEnter(other)
  local _, velY = other:vel()
  if self.splash and velY < -1 then synth({ wave = "noise", freq = 700, slide = -1200, dur = 0.25, vol = 0.25 }) end
end

function WaterZone:update(dt)
  -- dt is the seconds since the last frame
  local surfaceY = self.y + self.sy / 2
  local dragFactor = math.max(0, 1 - self.drag * dt)
  for _, other in ipairs(self:touching()) do
    local _, otherY = other:worldPos()
    local velX, velY, velZ = other:vel()
    -- clamp keeps lift fading smoothly near the surface so objects bob instead of shooting out
    local depth = clamp(surfaceY - otherY, 0, 1)
    other:setVel(velX * dragFactor, velY * dragFactor + self.lift * depth * dt, velZ * dragFactor)
  end
end

return WaterZone
