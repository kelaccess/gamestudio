-- @name Invincibility Frames
-- @category Combat
-- @about Player health with a short safe time after each hit, blinking, hearts on screen and respawn.
-- @needs nothing (attach to the player)
--
-- How to use: attach to the player object (named "player" or tagged "player").
-- Every enemy preset hurts the player through player:damage(n, attacker), so this
-- script decides how much each hit really costs. Change the settings below.

local Iframes = {}

-- settings (change these)
Iframes.health = 3
Iframes.invincibleTime = 1.2   -- seconds of safety after a hit
Iframes.blinkRate = 12         -- blinks per second while safe
Iframes.knockback = 6          -- push away from the attacker
Iframes.respawn = true         -- back to the start with full health when health runs out
Iframes.showHearts = true

function Iframes:init()
  self.maxHealth = self.health
  self.spawnX, self.spawnY, self.spawnZ = self.x, self.y, self.z
  self.safe = 0
end

function Iframes:update(dt)
  if self.safe > 0 then
    self.safe = self.safe - dt
    self.visible = self.safe <= 0 or flr(self.safe * self.blinkRate) % 2 == 0
  end
end

-- Returns true when the hit landed.
function Iframes:damage(amount, from)
  if self.safe > 0 or self.health <= 0 then return false end
  self.health = self.health - amount
  self.safe = self.invincibleTime
  synth("hit")

  if from and from.alive and self.knockback > 0 then
    local x, _, z = self:worldPos()
    local ax, _, az = from:worldPos()
    local dx, dz = x - ax, z - az
    local d = math.max(math.sqrt(dx * dx + dz * dz), 0.01)
    self:impulse(dx / d * self.knockback, self.knockback * 0.5, dz / d * self.knockback)
  end

  if self.health <= 0 then
    synth("lose")
    if self.respawn then
      self:setPos(self.spawnX, self.spawnY, self.spawnZ)
      self:setVel(0, 0, 0)
      self.health = self.maxHealth
      self.safe = self.invincibleTime * 2
    end
  end
  return true
end

function Iframes:draw()
  if not self.showHearts then return end
  for i = 1, self.maxHealth do
    circfill(8 + (i - 1) * 10, 8, 4, i <= self.health and 8 or 5)
  end
end

return Iframes
