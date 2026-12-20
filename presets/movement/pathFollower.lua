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

function PathFollower:update(dt)
  local count = #self.points
  if count < 2 then return end
  if self.wait > 0 then self.wait = self.wait - dt return end

  local p = self.points[self.target]
  local tx, ty, tz = self.startX + p[1], self.startY + p[2], self.startZ + p[3]
  local dx, dy, dz = tx - self.x, ty - self.y, tz - self.z
  local dist = math.sqrt(dx * dx + dy * dy + dz * dz)
  local step = self.speed * dt

  if dist <= step then
    self:setPos(tx, ty, tz)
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

  self:move(dx / dist * step, dy / dist * step, dz / dist * step)
  if self.faceForward and (dx * dx + dz * dz) > 0.0001 then
    self.ry = math.deg(math.atan(-dx, -dz))
  end
end

return PathFollower
