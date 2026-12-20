-- @name Sentry
-- @category Enemies
-- @about Sweeps its gaze back and forth; when it really sees the player it raises the alarm.
-- @needs nothing
--
-- How to use: attach to a guard or camera. Its front is the -Z side. It can only
-- see inside its view cone and not through walls. When alerted it sets
-- `alerted = true` on nearby "enemy" objects and calls their `alert(sentry)` if they
-- have one (the Chaser preset starts chasing). Change the settings below.

local Sentry = {}

-- settings (change these)
Sentry.viewRange = 12
Sentry.viewAngle = 60      -- width of the view cone in degrees
Sentry.scanAngle = 45      -- how far it looks left and right
Sentry.scanSpeed = 1
Sentry.eyeHeight = 0.4     -- eyes are this far above its centre
Sentry.alertRadius = 15    -- wakes up enemies within this distance
Sentry.forgetTime = 3      -- seconds without seeing the player before calming down
Sentry.showCone = true     -- draw the edges of the view cone
Sentry.alarmColor = 0xff3030

local function findPlayer()
  return find("player") or findAll("player")[1]
end

local function canSee(self, p)
  local x, y, z = self:worldPos()
  y = y + self.eyeHeight
  local px, py, pz = p:worldPos()
  local dx, dy, dz = px - x, py - y, pz - z
  local d = math.sqrt(dx * dx + dy * dy + dz * dz)
  if d > self.viewRange or d < 0.01 then return false end
  local fx, _, fz = self:forward()
  local fl, hl = math.sqrt(fx * fx + fz * fz), math.sqrt(dx * dx + dz * dz)
  if fl > 0.01 and hl > 0.01 and (fx * dx + fz * dz) / (fl * hl) < math.cos(math.rad(self.viewAngle / 2)) then
    return false
  end
  local s = 0.7   -- start the ray outside our own body
  local hit = raycast(x + dx / d * s, y + dy / d * s, z + dz / d * s, dx / d, dy / d, dz / d, d)
  return hit == nil or hit == p
end

function Sentry:init()
  self.baseRy = self.ry
  self.baseColor = self.color
  self.t = 0
  self.alarm = 0          -- time left before it calms down
end

function Sentry:update(dt)
  self.t = self.t + dt
  local p = findPlayer()
  local sees = p and canSee(self, p)

  if sees then
    if self.alarm <= 0 then
      synth("blip", { freq = 1400 })
      for _, o in ipairs(findAll("enemy")) do
        if o ~= self and self:dist(o) < self.alertRadius then
          o.alerted = true
          if o.alert then o:alert(self) end
        end
      end
    end
    self.alarm = self.forgetTime
    local px, _, pz = p:worldPos()
    self:lookAt(px, self.y, pz)
    self.color = self.alarmColor
  elseif self.alarm > 0 then
    self.alarm = self.alarm - dt
    if self.alarm <= 0 then
      self.color = self.baseColor
      self.t = 0
    end
  else
    self.ry = self.baseRy + math.sin(self.t * self.scanSpeed) * self.scanAngle
  end
  self.seesPlayer = sees or false
end

function Sentry:draw()
  local x, y, z = self:worldPos()
  local sx, sy = worldToScreen(x, y + 1.2, z)
  if sx and self.alarm > 0 then
    text(self.seesPlayer and "!" or "?", sx, sy, self.seesPlayer and 8 or 10, nil, "center")
  end
  if not (self.showCone and sx) then return end
  local fx, _, fz = self:forward()
  local a = math.atan(fz, fx)
  local half = math.rad(self.viewAngle / 2)
  local ex, ey = worldToScreen(x, y, z)
  for _, side in ipairs({ -half, half }) do
    local cx, cy = worldToScreen(x + math.cos(a + side) * self.viewRange, y, z + math.sin(a + side) * self.viewRange)
    if ex and cx then line(ex, ey, cx, cy, 10, 1) end
  end
end

return Sentry
