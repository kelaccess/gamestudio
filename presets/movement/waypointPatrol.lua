-- @name Waypoint patrol
-- @category Movement
-- @about Walks between objects you name (for example empties called "wp1", "wp2", "wp3"), pausing at each.
-- @needs a character body (or no body: then set hasBody to false)
--
-- How to use: place some empty objects where the guard should walk and
-- type their names in the list below. Missing names are skipped.

local WaypointPatrol = {}

-- settings (change these)
WaypointPatrol.waypoints = { "wp1", "wp2", "wp3" }
WaypointPatrol.speed = 3
WaypointPatrol.waitTime = 1      -- pause at each waypoint, in seconds
WaypointPatrol.turnSpeed = 8     -- how quickly it turns toward the next waypoint
WaypointPatrol.reachDistance = 0.5
WaypointPatrol.hasBody = true    -- set to false if the object has no physics body

function WaypointPatrol:init()
  self.index = 1
  self.wait = 0
end

-- returns the current waypoint object, skipping names that do not exist
function WaypointPatrol:currentPoint()
  for _ = 1, #self.waypoints do
    local point = find(self.waypoints[self.index])
    if point then return point end
    self.index = self.index % #self.waypoints + 1
  end
  return nil
end

function WaypointPatrol:walk(velX, velZ, dt)
  if self.hasBody then
    -- nil in setVel keeps the current vertical velocity (gravity)
    self:setVel(velX, nil, velZ)
  else
    self:move(velX * dt, 0, velZ * dt)
  end
end

-- dt is the number of seconds since the last frame
function WaypointPatrol:update(dt)
  local point = #self.waypoints > 0 and self:currentPoint()
  if not point or self.wait > 0 then
    self.wait = self.wait - dt
    self:walk(0, 0, dt)
    return
  end

  local posX, _, posZ = self:worldPos()
  local pointX, _, pointZ = point:worldPos()
  local deltaX, deltaZ = pointX - posX, pointZ - posZ
  local distance = math.sqrt(deltaX * deltaX + deltaZ * deltaZ)

  if distance < self.reachDistance then
    self.index = self.index % #self.waypoints + 1
    self.wait = self.waitTime
    self:walk(0, 0, dt)
    return
  end

  self:walk(deltaX / distance * self.speed, deltaZ / distance * self.speed, dt)
  local targetAngle = math.deg(math.atan(-deltaX, -deltaZ))
  local angleDiff = (targetAngle - self.ry + 540) % 360 - 180
  self.ry = self.ry + angleDiff * math.min(1, dt * self.turnSpeed)
end

return WaypointPatrol
