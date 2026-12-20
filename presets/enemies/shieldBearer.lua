-- @name Shield Bearer
-- @category Enemies
-- @about Holds a shield that blocks every hit from the front; you have to get behind it.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to an enemy. It slowly turns to face the player and
-- creeps toward them. Hits coming from inside the shield arc are blocked.
-- Change the settings below.

local Shield = {}

-- settings (change these)
Shield.shieldAngle = 120   -- width of the protected front arc in degrees
Shield.turnSpeed = 60      -- degrees per second (slow, so the player can flank)
Shield.speed = 1           -- creeping speed
Shield.makeShield = true   -- adds a visible shield plate in front of it
Shield.shieldColor = 0x6080ff
Shield.power = 1
Shield.health = 4

local function findPlayer()
  return find("player") or findAll("player")[1]
end

function Shield:init()
  if self.makeShield then
    self.plate = spawn("cube", { parent = self, z = -0.6, sx = 1.2, sy = 1.2, sz = 0.15, color = self.shieldColor })
  end
  self.cooldown = 0
end

-- dt is the seconds passed since the last frame
function Shield:update(dt)
  self.cooldown = math.max(0, self.cooldown - dt)
  if self.plate and self.plate.alive then
    -- approach() smoothly fades the shield glow back down to 0
    self.plate.emissive = approach(self.plate.emissive, 0, dt * 4)
  end
  local player = findPlayer()
  if not player then return end

  local selfX, _, selfZ = self:worldPos()
  local playerX, _, playerZ = player:worldPos()
  local targetYaw = math.deg(math.atan(selfX - playerX, selfZ - playerZ))   -- the angle that faces the player
  local yawDiff = (targetYaw - self.ry + 180) % 360 - 180
  self.ry = self.ry + clamp(yawDiff, -self.turnSpeed * dt, self.turnSpeed * dt)

  -- dist() measures straight-line distance in metres to another object
  local distance = self:dist(player)
  if distance > 1.5 then
    self:moveLocal(0, 0, -self.speed * dt)
  elseif self.cooldown <= 0 then
    -- damage() is the standard function used to hurt an object with health
    if player.damage then
      player:damage(self.power, self)
    else
      player.health = (player.health or 3) - self.power
    end
    synth("hit")
    self.cooldown = 1
  end
end

-- damage() is the standard function other scripts call to hurt this enemy.
-- Returns false when the hit was blocked.
function Shield:damage(amount, from)
  if from and from.alive then
    local selfX, _, selfZ = self:worldPos()
    local attackerX, _, attackerZ = from:worldPos()
    local forwardX, _, forwardZ = self:forward()
    local dirX, dirZ = attackerX - selfX, attackerZ - selfZ
    local distance = math.sqrt(dirX * dirX + dirZ * dirZ)
    if distance > 0.01 and (forwardX * dirX + forwardZ * dirZ) / distance > math.cos(math.rad(self.shieldAngle / 2)) then
      synth("blip", { freq = 1600 })
      if self.plate and self.plate.alive then self.plate.emissive = 1 end
      return false
    end
  end
  self.health = self.health - amount
  if self.health <= 0 then
    synth("explode")
    self:destroy()
  end
  return true
end

return Shield
