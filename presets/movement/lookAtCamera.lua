-- @name Look-at camera
-- @category Camera
-- @about A fixed camera (like a security camera or a horror game shot) that stays put and turns to watch the player.
-- @needs nothing. Watches an object named "player" (or the first one tagged "player").
--
-- How to use: put an empty object where the camera should stand and attach
-- this script. With several of these, set `activeRange` so the closest one
-- in range takes over as the player walks around.

local LookAtCamera = {}

-- settings (change these)
LookAtCamera.targetName = "player"
LookAtCamera.lookHeight = 0.8   -- aim this far above the target's centre
LookAtCamera.smoothness = 6     -- how quickly it turns to follow
LookAtCamera.activeRange = 0    -- above 0 = only use this camera while the player is this close
LookAtCamera.zoomFov = true     -- narrow the view when the player is far away

function LookAtCamera:findTarget()
  if self.target and self.target.alive then return self.target end
  self.target = find(self.targetName) or findAll(self.targetName)[1]
  return self.target
end

function LookAtCamera:update(dt)
  local target = self:findTarget()
  if not target then return end
  local dist = self:dist(target)
  if self.activeRange > 0 and dist > self.activeRange then return end

  local tx, ty, tz = target:worldPos()
  ty = ty + self.lookHeight
  if not self.aimX then self.aimX, self.aimY, self.aimZ = tx, ty, tz end
  local t = 1 - math.exp(-self.smoothness * dt)
  self.aimX, self.aimY, self.aimZ = lerp(self.aimX, tx, t), lerp(self.aimY, ty, t), lerp(self.aimZ, tz, t)

  local x, y, z = self:worldPos()
  cam.pos(x, y, z)
  cam.lookAt(self.aimX, self.aimY, self.aimZ)
  if self.zoomFov then cam.fov(clamp(900 / math.max(dist, 1), 25, 70)) end
end

return LookAtCamera
