-- @name Health Bars
-- @category Combat
-- @about Draws a small health bar floating above enemies.
-- @needs enemies with a `health` value
--
-- How to use: either
--   * attach to ONE empty object: it draws a bar over every object tagged "enemy", or
--   * attach to an empty that is a child of an enemy: it draws a bar for that parent only.
-- The bar starts full at whatever health the enemy had the first time it was seen.
-- Change the settings below.

local HealthBars = {}

-- settings (change these)
HealthBars.watchTag = "enemy"
HealthBars.width = 24          -- in game pixels
HealthBars.height = 3
HealthBars.lift = 0.5          -- metres above the top of the enemy
HealthBars.maxDistance = 30    -- hide bars further than this from the camera
HealthBars.hideWhenFull = false
HealthBars.barColor = 0x40e040
HealthBars.lowColor = 0xe04040 -- used below a third of health

local function drawBar(self, o, cx, cy, cz)
  local hp = o.health
  if type(hp) ~= "number" or not o.visible then return end
  o.maxHealth = o.maxHealth or math.max(hp, 1)
  local frac = clamp(hp / o.maxHealth, 0, 1)
  if self.hideWhenFull and frac >= 1 then return end

  local x, y, z = o:worldPos()
  local dx, dy, dz = x - cx, y - cy, z - cz
  if dx * dx + dy * dy + dz * dz > self.maxDistance ^ 2 then return end
  local sx, sy = worldToScreen(x, y + o.sy * 0.5 + self.lift, z)
  if not sx then return end

  local col = frac > 0.33 and self.barColor or self.lowColor
  bar(sx - self.width / 2, sy - self.height / 2, self.width, self.height, frac, col, 0x202020)
end

function HealthBars:draw()
  local cx, cy, cz = cam.pos()
  local owner = self.parent
  if owner then
    drawBar(self, owner, cx, cy, cz)
    return
  end
  for _, o in ipairs(findAll(self.watchTag)) do
    drawBar(self, o, cx, cy, cz)
  end
end

return HealthBars
