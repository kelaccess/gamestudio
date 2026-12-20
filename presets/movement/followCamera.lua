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

-- dt is the number of seconds since the last frame
function FollowCamera:update(dt)
  local target = self:findTarget()
  if not target then return end

  local targetX, targetY, targetZ = target:worldPos()
  local yawRad = math.rad(target.ry)
  local backX, backZ = math.sin(yawRad), math.cos(yawRad)

  local distance = self.distance
  if self.avoidWalls then
    -- raycast() shoots an invisible line to check if a wall sits between target and camera
    local hit, hitDistance = raycast(targetX, targetY + self.height, targetZ, backX, 0, backZ, distance)
    if hit and hit ~= target then distance = math.max(1, hitDistance - 0.3) end
  end
  local wantX = targetX + backX * distance
  local wantY = targetY + self.height
  local wantZ = targetZ + backZ * distance

  local camX, camY, camZ = cam.pos()
  if not self.started then
    camX, camY, camZ, self.started = wantX, wantY, wantZ, true
  end
  -- frame-rate-independent smoothing factor between 0 and 1
  local blend = 1 - math.exp(-self.smoothness * dt)
  cam.pos(lerp(camX, wantX, blend), lerp(camY, wantY, blend), lerp(camZ, wantZ, blend))
  cam.lookAt(targetX, targetY + self.lookHeight, targetZ)
end

return FollowCamera
