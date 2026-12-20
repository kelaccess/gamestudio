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

-- hue, saturation, value (all 0..1) to a 0xRRGGBB colour
local function hsv(h, s, v)
  local i = math.floor(h * 6) % 6
  local f = h * 6 - math.floor(h * 6)
  local p, q, t = v * (1 - s), v * (1 - f * s), v * (1 - (1 - f) * s)
  local r, g, b
  if i == 0 then r, g, b = v, t, p
  elseif i == 1 then r, g, b = q, v, p
  elseif i == 2 then r, g, b = p, v, t
  elseif i == 3 then r, g, b = p, q, v
  elseif i == 4 then r, g, b = t, p, v
  else r, g, b = v, p, q end
  return flr(r * 255) * 65536 + flr(g * 255) * 256 + flr(b * 255)
end

function ColorCycle:init()
  self.hue = rnd(1)
  self.emissive = self.glow
end

function ColorCycle:update(dt)
  self.hue = (self.hue + dt * self.speed) % 1
  local c = hsv(self.hue, self.saturation, self.brightness)
  self.color = c
  if self.tintLight then self:light(c, 8, 1.2) end
end

return ColorCycle
