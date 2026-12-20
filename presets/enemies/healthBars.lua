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

local function drawBar(self, target, camX, camY, camZ)
  local hp = target.health
  if type(hp) ~= "number" or not target.visible then return end
  target.maxHealth = target.maxHealth or math.max(hp, 1)
  local healthFraction = clamp(hp / target.maxHealth, 0, 1)
  if self.hideWhenFull and healthFraction >= 1 then return end

  -- worldPos() gives the enemy's actual position in the 3D scene
  local targetX, targetY, targetZ = target:worldPos()
  local dirX, dirY, dirZ = targetX - camX, targetY - camY, targetZ - camZ
  if dirX * dirX + dirY * dirY + dirZ * dirZ > self.maxDistance ^ 2 then return end
  -- worldToScreen() converts a 3D point into 2D screen pixel coordinates
  local screenX, screenY = worldToScreen(targetX, targetY + target.sy * 0.5 + self.lift, targetZ)
  if not screenX then return end

  local barCol = healthFraction > 0.33 and self.barColor or self.lowColor
  bar(screenX - self.width / 2, screenY - self.height / 2, self.width, self.height, healthFraction, barCol, 0x202020)
end

function HealthBars:draw()
  local camX, camY, camZ = cam.pos()
  local owner = self.parent
  if owner then
    drawBar(self, owner, camX, camY, camZ)
    return
  end
  for _, target in ipairs(findAll(self.watchTag)) do
    drawBar(self, target, camX, camY, camZ)
  end
end

return HealthBars
