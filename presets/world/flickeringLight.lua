-- @name Flickering light
-- @category Effects
-- @about A torch or candle: a warm light that flickers and makes the object glow.
-- @needs nothing
--
-- How to use: attach to a torch head, candle or lamp. The object itself
-- becomes the light, so you don't need to add one.

local FlickeringLight = {}

-- settings (change these)
FlickeringLight.lightColor = 0xff9a40
FlickeringLight.range = 9          -- how far the light reaches
FlickeringLight.brightness = 1.4
FlickeringLight.flicker = 0.35     -- 0 = steady, 1 = wild
FlickeringLight.flickerSpeed = 12  -- how fast it flickers

function FlickeringLight:init()
  self.flame = rnd(100)
  self.unlit = true
end

function FlickeringLight:update(dt)
  self.flame = self.flame + dt * self.flickerSpeed
  -- two wobbles at different speeds plus a little noise looks like fire
  local f = math.sin(self.flame) * 0.5 + math.sin(self.flame * 2.7 + 1.3) * 0.35 + (rnd(0.3) - 0.15)
  local power = math.max(0.05, self.brightness * (1 + f * self.flicker))
  self:light(self.lightColor, self.range, power)
  self.emissive = clamp(0.6 + f * self.flicker, 0, 1)
end

return FlickeringLight
