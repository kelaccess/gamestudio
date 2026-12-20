-- @name Top-down camera
-- @category Camera
-- @about Looks down on the player from above, following smoothly. Can be flat (orthographic) or tilted.
-- @needs nothing. Follows an object named "player" (or the first one tagged "player").
--
-- How to use: add an empty object and attach this script. Pairs with the
-- top-down and twin-stick player scripts (W moves up the screen).

local TopDownCamera = {}

-- settings (change these)
TopDownCamera.targetName = "player"
TopDownCamera.height = 16      -- how high above the player
TopDownCamera.tilt = 4         -- how far toward the bottom of the screen (0 = straight down)
TopDownCamera.smoothness = 6   -- higher = snappier
TopDownCamera.orthoSize = 0    -- above 0 = flat orthographic view showing this many units
TopDownCamera.zoomWithWheel = true

function TopDownCamera:init()
  if self.orthoSize > 0 then cam.ortho(self.orthoSize) end
  self.zoom = 1
end

function TopDownCamera:findTarget()
  if self.target and self.target.alive then return self.target end
  self.target = find(self.targetName) or findAll(self.targetName)[1]
  return self.target
end

function TopDownCamera:update(dt)
  local target = self:findTarget()
  if not target then return end

  if self.zoomWithWheel then
    self.zoom = clamp(self.zoom - wheel() * 0.1, 0.4, 2.5)
    if self.orthoSize > 0 then cam.ortho(self.orthoSize * self.zoom) end
  end

  -- slide the point we look at toward the player, then hang the camera above it
  local tx, ty, tz = target:worldPos()
  if not self.lookX then self.lookX, self.lookY, self.lookZ = tx, ty, tz end
  local t = 1 - math.exp(-self.smoothness * dt)
  self.lookX, self.lookY, self.lookZ = lerp(self.lookX, tx, t), lerp(self.lookY, ty, t), lerp(self.lookZ, tz, t)

  -- a tiny tilt is always kept so the camera knows which way is "up the screen"
  local back = math.max(self.tilt, 0.01) * self.zoom
  cam.pos(self.lookX, self.lookY + self.height * self.zoom, self.lookZ + back)
  cam.lookAt(self.lookX, self.lookY, self.lookZ)
end

return TopDownCamera
