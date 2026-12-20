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

-- dt is the seconds passed since the last frame
function Iframes:update(dt)
  if self.safe > 0 then
    self.safe = self.safe - dt
    self.visible = self.safe <= 0 or flr(self.safe * self.blinkRate) % 2 == 0
  end
end

-- damage() is the standard function other scripts call to hurt the player.
-- Returns true when the hit landed.
function Iframes:damage(amount, from)
  if self.safe > 0 or self.health <= 0 then return false end
  self.health = self.health - amount
  self.safe = self.invincibleTime
  synth("hit")

  if from and from.alive and self.knockback > 0 then
    -- worldPos() gives each object's actual position in the 3D scene
    local selfX, _, selfZ = self:worldPos()
    local attackerX, _, attackerZ = from:worldPos()
    local dirX, dirZ = selfX - attackerX, selfZ - attackerZ
    local distance = math.max(math.sqrt(dirX * dirX + dirZ * dirZ), 0.01)
    -- impulse() gives a physics body a sudden push
    self:impulse(dirX / distance * self.knockback, self.knockback * 0.5, dirZ / distance * self.knockback)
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
  for heartIndex = 1, self.maxHealth do
    circfill(8 + (heartIndex - 1) * 10, 8, 4, heartIndex <= self.health and 8 or 5)
  end
end

return Iframes
