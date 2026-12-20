-- @name Path follower
-- @category Movement
-- @about Moves along a list of points at a steady speed, looping or going back and forth.
-- @needs nothing (add a kinematic body if it should carry or push things)
--
-- How to use: attach to a platform, enemy or train. The points below are
-- offsets from where the object starts, so you can place it anywhere.

local PathFollower = {}

-- settings (change these)
PathFollower.points = {    -- {x, y, z} offsets from the start position
  { 0, 0, 0 },
  { 6, 0, 0 },
  { 6, 3, -6 },
  { 0, 0, -6 },
}
PathFollower.speed = 3         -- units per second
PathFollower.mode = "loop"     -- "loop" (back to the first point) or "pingpong" (reverse at the ends)
PathFollower.waitTime = 0      -- pause at every point, in seconds
PathFollower.faceForward = false -- turn to face the direction of travel

function PathFollower:init()
  self.startX, self.startY, self.startZ = self.x, self.y, self.z
  self.target = math.min(2, #self.points)
  self.direction = 1
  self.wait = 0
end

-- dt is the number of seconds since the last frame
function PathFollower:update(dt)
  local count = #self.points
  if count < 2 then return end
  if self.wait > 0 then self.wait = self.wait - dt return end

  local point = self.points[self.target]
  local targetX = self.startX + point[1]
  local targetY = self.startY + point[2]
  local targetZ = self.startZ + point[3]
  local deltaX, deltaY, deltaZ = targetX - self.x, targetY - self.y, targetZ - self.z
  local distance = math.sqrt(deltaX * deltaX + deltaY * deltaY + deltaZ * deltaZ)
  local step = self.speed * dt

  if distance <= step then
    self:setPos(targetX, targetY, targetZ)
    self.wait = self.waitTime
    -- choose the next point
    if self.mode == "pingpong" then
      if self.target + self.direction < 1 or self.target + self.direction > count then
        self.direction = -self.direction
      end
      self.target = self.target + self.direction
    else
      self.target = self.target % count + 1
    end
    return
  end

  self:move(deltaX / distance * step, deltaY / distance * step, deltaZ / distance * step)
  if self.faceForward and (deltaX * deltaX + deltaZ * deltaZ) > 0.0001 then
    self.ry = math.deg(math.atan(-deltaX, -deltaZ))
  end
end

return PathFollower
