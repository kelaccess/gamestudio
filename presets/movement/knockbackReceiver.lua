-- @name Knockback receiver
-- @category Movement
-- @about Gets bounced away (and flashes) when touching anything tagged "hazard", or when another script calls obj:knockback(...).
-- @needs a dynamic or character body (auto-added if missing)
--
-- How to use: attach to an enemy, crate or dummy. Tag dangerous things
-- "hazard". From any other script you can also do:
--   target:knockback(attacker)        -- pushed away from the attacker
--   target:knockback(x, y, z, power)  -- pushed away from a point
-- While stunned, self.stunned is true (other scripts can pause their AI).

local KnockbackReceiver = {}

-- settings (change these)
KnockbackReceiver.power = 10        -- sideways push
KnockbackReceiver.lift = 5          -- upward pop
KnockbackReceiver.stunTime = 0.4    -- seconds before it can be hit again
KnockbackReceiver.hazardTag = "hazard"
KnockbackReceiver.flashColor = 0xff4040

function KnockbackReceiver:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
  self.stunLeft = 0
  self.stunned = false
  self.normalColor = self.color
end

function KnockbackReceiver:knockback(sourceOrX, powerOrY, sourceZ, power)
  if self.stunLeft > 0 then return end
  local fromX, fromZ
  if type(sourceOrX) == "number" then
    fromX, fromZ = sourceOrX, sourceZ
  elseif sourceOrX and sourceOrX.alive then
    fromX, _, fromZ = sourceOrX:worldPos()
    power = powerOrY
  else
    return
  end
  power = power or self.power
  local posX, _, posZ = self:worldPos()
  local deltaX, deltaZ = posX - fromX, posZ - fromZ
  local length = math.sqrt(deltaX * deltaX + deltaZ * deltaZ)
  if length < 0.001 then deltaX, deltaZ, length = 0, 1, 1 end
  self:setVel(deltaX / length * power, self.lift, deltaZ / length * power)
  self.stunLeft = self.stunTime
  self.color = self.flashColor
  synth("hit")
end

-- dt is the number of seconds since the last frame
function KnockbackReceiver:update(dt)
  for _, other in ipairs(self:touching()) do
    if other.tag == self.hazardTag then
      self:knockback(other)
      break
    end
  end

  if self.stunLeft > 0 then
    self.stunLeft = self.stunLeft - dt
    self.stunned = true
    if self.stunLeft <= 0 then self.color = self.normalColor end
  else
    self.stunned = false
  end
end

return KnockbackReceiver
