-- @name Smooth zoom camera
-- @category Camera
-- @about Follow camera at a fixed angle with smooth zoom: mouse wheel or +/- keys, right mouse button to aim in.
-- @needs nothing. Follows an object named "player" (or the first one tagged "player").
--
-- How to use: add an empty object and attach this script. Zoom changes the
-- distance; holding the right mouse button narrows the field of view like
-- looking down a scope.

local SmoothZoomCamera = {}

-- settings (change these)
SmoothZoomCamera.targetName = "player"
SmoothZoomCamera.distance = 9    -- starting distance
SmoothZoomCamera.minDistance = 3
SmoothZoomCamera.maxDistance = 25
SmoothZoomCamera.angle = 35      -- degrees looking down
SmoothZoomCamera.zoomStep = 1.5  -- distance change per wheel notch
SmoothZoomCamera.smoothness = 6  -- how quickly the zoom catches up
SmoothZoomCamera.fov = 60        -- normal field of view
SmoothZoomCamera.aimFov = 25     -- field of view while holding the right mouse button

function SmoothZoomCamera:init()
  self.wantDistance = self.distance
  self.nowDistance = self.distance
  self.nowFov = self.fov
end

function SmoothZoomCamera:findTarget()
  if self.target and self.target.alive then return self.target end
  self.target = find(self.targetName) or findAll(self.targetName)[1]
  return self.target
end

-- dt is the number of seconds since the last frame
function SmoothZoomCamera:update(dt)
  local target = self:findTarget()
  if not target then return end

  self.wantDistance = self.wantDistance - wheel() * self.zoomStep
  -- key() is true while the key is held
  if key("=") then self.wantDistance = self.wantDistance - 10 * dt end
  if key("-") then self.wantDistance = self.wantDistance + 10 * dt end
  self.wantDistance = clamp(self.wantDistance, self.minDistance, self.maxDistance)

  -- frame-rate-independent smoothing factor between 0 and 1
  local blend = 1 - math.exp(-self.smoothness * dt)
  self.nowDistance = lerp(self.nowDistance, self.wantDistance, blend)
  -- mbtn(2) is true while the right mouse button is held
  self.nowFov = lerp(self.nowFov, mbtn(2) and self.aimFov or self.fov, blend)
  cam.fov(self.nowFov)

  local targetX, targetY, targetZ = target:worldPos()
  local angleRad = math.rad(self.angle)
  cam.pos(targetX, targetY + math.sin(angleRad) * self.nowDistance, targetZ + math.cos(angleRad) * self.nowDistance)
  cam.lookAt(targetX, targetY + 0.5, targetZ)
end

return SmoothZoomCamera
