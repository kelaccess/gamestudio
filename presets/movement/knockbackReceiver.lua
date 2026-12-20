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

function KnockbackReceiver:knockback(a, b, c, power)
  if self.stunLeft > 0 then return end
  local fromX, fromZ
  if type(a) == "number" then
    fromX, fromZ = a, c
  elseif a and a.alive then
    fromX, _, fromZ = a:worldPos()
    power = b
  else
    return
  end
  power = power or self.power
  local x, _, z = self:worldPos()
  local dx, dz = x - fromX, z - fromZ
  local len = math.sqrt(dx * dx + dz * dz)
  if len < 0.001 then dx, dz, len = 0, 1, 1 end
  self:setVel(dx / len * power, self.lift, dz / len * power)
  self.stunLeft = self.stunTime
  self.color = self.flashColor
  synth("hit")
end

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
