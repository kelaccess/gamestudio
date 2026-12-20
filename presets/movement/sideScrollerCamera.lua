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

function SideScrollerCamera:update(dt)
  local target = self:findTarget()
  if not target then return end
  local tx, ty, tz = target:worldPos()

  if not self.focusX then self.focusX, self.focusY, self.ahead = tx, ty, 0 end

  -- look ahead in the direction the player is running
  local vx = target:vel()
  if math.abs(vx) > 0.5 then
    self.ahead = approach(self.ahead, sgn(vx) * self.lookAhead, self.lookAhead * dt)
  end

  -- only follow vertically when the player leaves the dead zone
  local wantY = self.focusY
  if ty > self.focusY + self.deadZone then wantY = ty - self.deadZone end
  if ty < self.focusY - self.deadZone then wantY = ty + self.deadZone end

  local t = 1 - math.exp(-self.smoothness * dt)
  self.focusX = lerp(self.focusX, tx + self.ahead, t)
  self.focusY = lerp(self.focusY, wantY, t)

  cam.pos(self.focusX, self.focusY + self.height, tz + self.distance)
  cam.lookAt(self.focusX, self.focusY + self.height * 0.5, tz)
end

return SideScrollerCamera
