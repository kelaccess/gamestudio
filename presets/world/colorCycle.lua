-- @name Color cycle
-- @category Effects
-- @about Slowly runs through every colour of the rainbow.
-- @needs nothing
--
-- How to use: attach to any object. Turn on tintLight to also give it a
-- point light that changes colour with it.

local ColorCycle = {}

-- settings (change these)
ColorCycle.speed = 0.25       -- full rainbows per second
ColorCycle.saturation = 0.8   -- 0 = grey, 1 = full colour
ColorCycle.brightness = 1     -- 0 = black, 1 = full brightness
ColorCycle.glow = 0.3         -- how much it glows on its own (0 = not at all)
ColorCycle.tintLight = false  -- true = it also lights up its surroundings

-- Converts hue, saturation, and brightness (all 0..1) to a 0xRRGGBB color
local function hsvToHex(hue, saturation, brightness)
  local sector = math.floor(hue * 6) % 6
  local fraction = hue * 6 - math.floor(hue * 6)
  local low = brightness * (1 - saturation)
  local falling = brightness * (1 - fraction * saturation)
  local rising = brightness * (1 - (1 - fraction) * saturation)
  local red, green, blue
  if sector == 0 then red, green, blue = brightness, rising, low
  elseif sector == 1 then red, green, blue = falling, brightness, low
  elseif sector == 2 then red, green, blue = low, brightness, rising
  elseif sector == 3 then red, green, blue = low, falling, brightness
  elseif sector == 4 then red, green, blue = rising, low, brightness
  else red, green, blue = brightness, low, falling end
  return flr(red * 255) * 65536 + flr(green * 255) * 256 + flr(blue * 255)
end

function ColorCycle:init()
  self.hue = rnd(1)
  self.emissive = self.glow
end

function ColorCycle:update(dt)
  -- Wrap hue from 0 back to 1 using % so the rainbow loops seamlessly
  self.hue = (self.hue + dt * self.speed) % 1
  local currentColor = hsvToHex(self.hue, self.saturation, self.brightness)
  self.color = currentColor
  if self.tintLight then self:light(currentColor, 8, 1.2) end
end

return ColorCycle
