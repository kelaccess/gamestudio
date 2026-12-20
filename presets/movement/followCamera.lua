-- @name Follow camera
-- @category Camera
-- @about Chase camera that stays behind the target, swinging around smoothly when it turns.
-- @needs nothing. Follows an object named "player" (or the first one tagged "player").
--
-- How to use: add an empty object (or any object) and attach this script.
-- "Behind" means the target's +Z side, because objects face -Z.
-- Works well with the car, tank, hover craft and flying scripts.

local FollowCamera = {}

-- settings (change these)
FollowCamera.targetName = "player"
FollowCamera.distance = 7      -- how far behind
FollowCamera.height = 3        -- how far above
FollowCamera.lookHeight = 1    -- aim this far above the target's centre
FollowCamera.smoothness = 5    -- higher = snappier, lower = lazier
FollowCamera.avoidWalls = true -- move closer when a wall is in the way

function FollowCamera:findTarget()
  if self.target and self.target.alive then return self.target end
  self.target = find(self.targetName) or findAll(self.targetName)[1]
  return self.target
end

function FollowCamera:update(dt)
  local target = self:findTarget()
  if not target then return end

  local tx, ty, tz = target:worldPos()
  local yawRad = math.rad(target.ry)
  local backX, backZ = math.sin(yawRad), math.cos(yawRad)

  local dist = self.distance
  if self.avoidWalls then
    local hit, hitDist = raycast(tx, ty + self.height, tz, backX, 0, backZ, dist)
    if hit and hit ~= target then dist = math.max(1, hitDist - 0.3) end
  end
  local wantX, wantY, wantZ = tx + backX * dist, ty + self.height, tz + backZ * dist

  local cx, cy, cz = cam.pos()
  if not self.started then
    cx, cy, cz, self.started = wantX, wantY, wantZ, true
  end
  local t = 1 - math.exp(-self.smoothness * dt)
  cam.pos(lerp(cx, wantX, t), lerp(cy, wantY, t), lerp(cz, wantZ, t))
  cam.lookAt(tx, ty + self.lookHeight, tz)
end

return FollowCamera
