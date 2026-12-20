-- @name Hit Flash
-- @category Combat
-- @about Makes any object hurtable: it flashes white when hit, gets knocked back and breaks at zero health.
-- @needs nothing (knockback only works with a dynamic or character body)
--
-- How to use: attach to a target dummy, crate or simple enemy. Anything that
-- calls obj:damage(n, attacker) hurts it. Change the settings below.

local HitFlash = {}

-- settings (change these)
HitFlash.health = 5
HitFlash.flashColor = 0xffffff
HitFlash.flashTime = 0.12    -- seconds the white flash lasts
HitFlash.knockback = 3       -- push away from the attacker
HitFlash.removeOnDeath = true

function HitFlash:init()
  self.baseColor = self.color
  self.baseEmissive = self.emissive
  self.flashLeft = 0
end

function HitFlash:update(dt)
  if self.flashLeft > 0 then
    self.flashLeft = self.flashLeft - dt
    if self.flashLeft <= 0 then
      self.color = self.baseColor
      self.emissive = self.baseEmissive
    end
  end
end

function HitFlash:damage(amount, from)
  if self.health <= 0 then return end
  self.health = self.health - amount
  self.flashLeft = self.flashTime
  self.color = self.flashColor
  self.emissive = 1
  synth("hit")

  if from and from.alive and self.knockback > 0 then
    local x, _, z = self:worldPos()
    local ax, _, az = from:worldPos()
    local dx, dz = x - ax, z - az
    local d = math.max(math.sqrt(dx * dx + dz * dz), 0.01)
    self:impulse(dx / d * self.knockback, self.knockback * 0.5, dz / d * self.knockback)
  end

  if self.health <= 0 then
    synth("explode")
    if self.removeOnDeath then self:destroy() end
  end
end

return HitFlash
