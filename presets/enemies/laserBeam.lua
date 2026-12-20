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
  self.t = 0
  self.cooldown = 0
  self.on = true
end

function Laser:update(dt)
  self.t = self.t + dt
  self.cooldown = math.max(0, self.cooldown - dt)
  self.ry = self.ry + self.sweepSpeed * dt
  if self.onTime > 0 then
    self.on = self.t % (self.onTime + self.offTime) < self.onTime
  end
  self.beamEnd = nil
  if not self.on then return end

  local x, y, z = self:worldPos()
  local fx, fy, fz = self:forward()
  x, y, z = x + fx * 0.6, y + fy * 0.6, z + fz * 0.6   -- start just outside the emitter
  local hit, dist = raycast(x, y, z, fx, fy, fz, self.range)
  if hit == self then hit, dist = nil, nil end
  dist = dist or self.range
  self.beamStart = { x, y, z }
  self.beamEnd = { x + fx * dist, y + fy * dist, z + fz * dist }

  if hit and self.cooldown <= 0 and (hit.damage or hit == findPlayer()) then
    hurt(hit, self.power, self)
    synth("hit")
    self.cooldown = self.tick
  end
end

function Laser:draw()
  if not self.beamEnd then return end
  local s, e = self.beamStart, self.beamEnd
  local x1, y1 = worldToScreen(s[1], s[2], s[3])
  local x2, y2 = worldToScreen(e[1], e[2], e[3])
  if not (x1 and x2) then return end
  local flicker = self.beamWidth + math.sin(time() * 40) * 0.5
  line(x1, y1, x2, y2, self.beamColor, flicker)
  circfill(x2, y2, 2, 7)
end

return Laser
