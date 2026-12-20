-- @name Side-scroller camera
-- @category Camera
-- @about Classic 2D-style side view: follows left/right with look-ahead and only moves up/down when needed.
-- @needs nothing. Follows an object named "player" (or the first one tagged "player").
--
-- How to use: add an empty object and attach this script. Pairs with the
-- platformer player. The camera looks along -Z, so the level runs along X.

local SideScrollerCamera = {}

-- settings (change these)
SideScrollerCamera.targetName = "player"
SideScrollerCamera.distance = 14   -- how far from the play line
SideScrollerCamera.height = 2      -- camera sits a bit above the player
SideScrollerCamera.lookAhead = 3   -- show more of the level in front of the player
SideScrollerCamera.deadZone = 1.5  -- vertical wiggle room before the camera follows up/down
SideScrollerCamera.smoothness = 4
SideScrollerCamera.orthoSize = 0   -- above 0 = flat orthographic view, like a real 2D game

function SideScrollerCamera:init()
  if self.orthoSize > 0 then cam.ortho(self.orthoSize) end
end

function SideScrollerCamera:findTarget()
  if self.target and self.target.alive then return self.target end
  self.target = find(self.targetName) or findAll(self.targetName)[1]
  return self.target
end

-- dt is the number of seconds since the last frame
function SideScrollerCamera:update(dt)
  local target = self:findTarget()
  if not target then return end
  local targetX, targetY, targetZ = target:worldPos()

  if not self.focusX then self.focusX, self.focusY, self.ahead = targetX, targetY, 0 end

  -- look ahead in the direction the player is running
  local velX = target:vel()
  if math.abs(velX) > 0.5 then
    -- approach() moves self.ahead toward the target without overshooting
    self.ahead = approach(self.ahead, sgn(velX) * self.lookAhead, self.lookAhead * dt)
  end

  -- only follow vertically when the player leaves the dead zone
  local wantY = self.focusY
  if targetY > self.focusY + self.deadZone then wantY = targetY - self.deadZone end
  if targetY < self.focusY - self.deadZone then wantY = targetY + self.deadZone end

  -- frame-rate-independent smoothing factor between 0 and 1
  local blend = 1 - math.exp(-self.smoothness * dt)
  self.focusX = lerp(self.focusX, targetX + self.ahead, blend)
  self.focusY = lerp(self.focusY, wantY, blend)

  cam.pos(self.focusX, self.focusY + self.height, targetZ + self.distance)
  cam.lookAt(self.focusX, self.focusY + self.height * 0.5, targetZ)
end

return SideScrollerCamera
