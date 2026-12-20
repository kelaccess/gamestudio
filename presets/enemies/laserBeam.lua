-- @name Laser Beam
-- @category Combat
-- @about Shoots a beam straight ahead that stops at walls and hurts whatever it hits.
-- @needs nothing (the beam is a raycast drawn on screen)
--
-- How to use: attach to an emitter object; the beam leaves its -Z side.
-- It can switch on and off on a timer and sweep around. Change the settings below.

local Laser = {}

-- settings (change these)
Laser.range = 20          -- longest beam in metres
Laser.power = 1           -- damage per tick
Laser.tick = 0.5          -- seconds between damage ticks
Laser.onTime = 2          -- seconds on (0 = always on)
Laser.offTime = 1.5       -- seconds off
Laser.sweepSpeed = 0      -- degrees per second it turns (0 = still)
Laser.beamColor = 0xff2040
Laser.beamWidth = 2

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

function Laser:init()
  self.elapsedTime = 0
  self.cooldown = 0
  self.on = true
end

-- dt is the seconds passed since the last frame
function Laser:update(dt)
  self.elapsedTime = self.elapsedTime + dt
  self.cooldown = math.max(0, self.cooldown - dt)
  self.ry = self.ry + self.sweepSpeed * dt
  if self.onTime > 0 then
    self.on = self.elapsedTime % (self.onTime + self.offTime) < self.onTime
  end
  self.beamEnd = nil
  if not self.on then return end

  local posX, posY, posZ = self:worldPos()
  local dirX, dirY, dirZ = self:forward()
  -- start just outside the emitter so the beam does not hit itself
  posX, posY, posZ = posX + dirX * 0.6, posY + dirY * 0.6, posZ + dirZ * 0.6
  -- raycast() checks what the beam hits first and how far away it is
  local hit, hitDistance = raycast(posX, posY, posZ, dirX, dirY, dirZ, self.range)
  if hit == self then hit, hitDistance = nil, nil end
  hitDistance = hitDistance or self.range
  self.beamStart = { posX, posY, posZ }
  self.beamEnd = { posX + dirX * hitDistance, posY + dirY * hitDistance, posZ + dirZ * hitDistance }

  if hit and self.cooldown <= 0 and (hit.damage or hit == findPlayer()) then
    hurt(hit, self.power, self)
    synth("hit")
    self.cooldown = self.tick
  end
end

function Laser:draw()
  if not self.beamEnd then return end
  local beamStart, beamEnd = self.beamStart, self.beamEnd
  -- worldToScreen() converts a 3D point into 2D screen pixel coordinates
  local startX, startY = worldToScreen(beamStart[1], beamStart[2], beamStart[3])
  local endX, endY = worldToScreen(beamEnd[1], beamEnd[2], beamEnd[3])
  if not (startX and endX) then return end
  local flicker = self.beamWidth + math.sin(time() * 40) * 0.5
  line(startX, startY, endX, endY, self.beamColor, flicker)
  circfill(endX, endY, 2, 7)
end

return Laser
