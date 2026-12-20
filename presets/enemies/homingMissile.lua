-- @name Homing Missile
-- @category Combat
-- @about Flies forward and steers toward its target, blowing up on contact.
-- @needs no body (it checks for hits with raycasts)
--
-- How to use: spawn it facing roughly the right way with
--   local m = spawn("cone", { x = x, y = y, z = z, ry = self.ry, scale = 0.3, script = "scripts/homingMissile.lua" })
--   m.owner = self      -- it never hits the one who fired it
--   m.target = enemy    -- optional; the default target is the player
-- Change the settings below.

local Missile = {}

-- settings (change these)
Missile.speed = 8           -- metres per second
Missile.turnRate = 2.5      -- how sharply it steers (higher = tighter turns)
Missile.lifetime = 6        -- seconds before it blows up on its own
Missile.power = 2           -- damage to whatever is caught in the blast
Missile.blastRadius = 2
Missile.blastForce = 8      -- push given to bodies in the blast

local function findPlayer()
  return find("player") or findAll("player")[1]
end

local function hurt(target, amount, from)
  if not target or not target.alive then return end
  if target.damage then
    target:damage(amount, from)
  elseif target == findPlayer() then
    target.health = (target.health or 3) - amount
  end
end

local function explode(self)
  local missileX, missileY, missileZ = self:worldPos()
  synth("explode")
  for _, other in ipairs(findAll()) do
    if other ~= self and other ~= self.owner and other.alive then
      -- dist() measures straight-line distance in metres from the object to a point
      local distance = other:dist(missileX, missileY, missileZ)
      if distance < self.blastRadius then
        local otherX, otherY, otherZ = other:worldPos()
        local pushScale = self.blastForce * (1 - distance / self.blastRadius) / math.max(distance, 0.1)
        -- impulse() gives a physics body a sudden push
        other:impulse(
          (otherX - missileX) * pushScale,
          (otherY - missileY) * pushScale + self.blastForce * 0.5,
          (otherZ - missileZ) * pushScale
        )
        hurt(other, self.power, self)
      end
    end
  end
  self:destroy()
end

function Missile:init()
  self.age = 0
  self.emissive = 0.5
end

-- dt is the seconds passed since the last frame
function Missile:update(dt)
  self.age = self.age + dt
  if self.age > self.lifetime then return explode(self) end

  local posX, posY, posZ = self:worldPos()
  local dirX, dirY, dirZ = self:forward()
  local target = self.target
  if not (target and target.alive) then target = findPlayer() end
  if target then
    local targetX, targetY, targetZ = target:worldPos()
    local toTargetX, toTargetY, toTargetZ = targetX - posX, targetY - posY, targetZ - posZ
    local distance = math.sqrt(toTargetX * toTargetX + toTargetY * toTargetY + toTargetZ * toTargetZ)
    if distance < 0.7 then return explode(self) end
    -- bend the flight direction a little toward the target each frame
    local turnAmount = math.min(1, self.turnRate * dt)
    dirX = dirX + (toTargetX / distance - dirX) * turnAmount
    dirY = dirY + (toTargetY / distance - dirY) * turnAmount
    dirZ = dirZ + (toTargetZ / distance - dirZ) * turnAmount
    -- lookAt() rotates the missile to face the new flight direction
    self:lookAt(posX + dirX, posY + dirY, posZ + dirZ)
    dirX, dirY, dirZ = self:forward()
  end

  local step = self.speed * dt
  -- raycast() checks if the line ahead hits a physics body
  local hit = raycast(posX, posY, posZ, dirX, dirY, dirZ, step)
  if hit and hit ~= self and hit ~= self.owner then return explode(self) end
  self:move(dirX * step, dirY * step, dirZ * step)
end

return Missile
