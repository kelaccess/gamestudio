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

local function canSee(self, player)
  local eyeX, eyeY, eyeZ = self:worldPos()
  eyeY = eyeY + self.eyeHeight
  local playerX, playerY, playerZ = player:worldPos()
  local dirX, dirY, dirZ = playerX - eyeX, playerY - eyeY, playerZ - eyeZ
  local distance = math.sqrt(dirX * dirX + dirY * dirY + dirZ * dirZ)
  if distance > self.viewRange or distance < 0.01 then return false end
  local forwardX, _, forwardZ = self:forward()
  local forwardLen = math.sqrt(forwardX * forwardX + forwardZ * forwardZ)
  local flatDist = math.sqrt(dirX * dirX + dirZ * dirZ)
  if forwardLen > 0.01 and flatDist > 0.01 then
    local alignment = (forwardX * dirX + forwardZ * dirZ) / (forwardLen * flatDist)
    if alignment < math.cos(math.rad(self.viewAngle / 2)) then
      return false
    end
  end
  local startOffset = 0.7   -- start the ray outside our own body
  -- raycast() checks if a wall blocks the line of sight to the player
  local hit = raycast(
    eyeX + dirX / distance * startOffset,
    eyeY + dirY / distance * startOffset,
    eyeZ + dirZ / distance * startOffset,
    dirX / distance,
    dirY / distance,
    dirZ / distance,
    distance
  )
  return hit == nil or hit == player
end

function Sentry:init()
  self.baseRy = self.ry
  self.baseColor = self.color
  self.elapsedTime = 0
  self.alarm = 0          -- time left before it calms down
end

-- dt is the seconds passed since the last frame
function Sentry:update(dt)
  self.elapsedTime = self.elapsedTime + dt
  local player = findPlayer()
  local sees = player and canSee(self, player)

  if sees then
    if self.alarm <= 0 then
      synth("blip", { freq = 1400 })
      for _, ally in ipairs(findAll("enemy")) do
        -- dist() measures straight-line distance in metres to another object
        if ally ~= self and self:dist(ally) < self.alertRadius then
          ally.alerted = true
          if ally.alert then ally:alert(self) end
        end
      end
    end
    self.alarm = self.forgetTime
    local playerX, _, playerZ = player:worldPos()
    -- lookAt() rotates the sentry to face the player
    self:lookAt(playerX, self.y, playerZ)
    self.color = self.alarmColor
  elseif self.alarm > 0 then
    self.alarm = self.alarm - dt
    if self.alarm <= 0 then
      self.color = self.baseColor
      self.elapsedTime = 0
    end
  else
    self.ry = self.baseRy + math.sin(self.elapsedTime * self.scanSpeed) * self.scanAngle
  end
  self.seesPlayer = sees or false
end

function Sentry:draw()
  local posX, posY, posZ = self:worldPos()
  -- worldToScreen() converts a 3D point into 2D screen pixel coordinates
  local iconX, iconY = worldToScreen(posX, posY + 1.2, posZ)
  if iconX and self.alarm > 0 then
    text(self.seesPlayer and "!" or "?", iconX, iconY, self.seesPlayer and 8 or 10, nil, "center")
  end
  if not (self.showCone and iconX) then return end
  local forwardX, _, forwardZ = self:forward()
  local baseAngle = math.atan(forwardZ, forwardX)
  local halfCone = math.rad(self.viewAngle / 2)
  local originX, originY = worldToScreen(posX, posY, posZ)
  for _, sideOffset in ipairs({ -halfCone, halfCone }) do
    local edgeX, edgeY = worldToScreen(
      posX + math.cos(baseAngle + sideOffset) * self.viewRange,
      posY,
      posZ + math.sin(baseAngle + sideOffset) * self.viewRange
    )
    if originX and edgeX then line(originX, originY, edgeX, edgeY, 10, 1) end
  end
end

return Sentry
