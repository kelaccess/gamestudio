-- @name First-person camera
-- @category Camera
-- @about Puts the camera in the player's head with mouse look, and turns the player to match.
-- @needs nothing. Uses an object named "player" (or the first one tagged "player").
--
-- How to use: add an empty object and attach this script. The player keeps
-- its own movement script (for example tank controls, which then move where
-- you look). Click to capture the mouse, Esc releases it.

local FirstPersonCamera = {}

-- settings (change these)
FirstPersonCamera.targetName = "player"
FirstPersonCamera.eyeHeight = 0.7    -- above the player's centre
FirstPersonCamera.mouseSpeed = 0.15
FirstPersonCamera.invertY = false
FirstPersonCamera.hidePlayer = true  -- hide the player's body so it does not block the view
FirstPersonCamera.headBob = 0.05     -- bounce while walking (0 = off)

function FirstPersonCamera:findTarget()
  if self.target and self.target.alive then return self.target end
  self.target = find(self.targetName) or findAll(self.targetName)[1]
  if self.target then
    self.yaw, self.pitch = self.target.ry, 0
    if self.hidePlayer then self.target.visible = false end
  end
  return self.target
end

function FirstPersonCamera:update(dt)
  local target = self:findTarget()
  if not target then return end

  if mbtnp(1) and not mouseLocked() then lockMouse(true) end
  if mouseLocked() or pads() > 0 then
    local dx, dy = look()
    if self.invertY then dy = -dy end
    self.yaw = self.yaw - dx * self.mouseSpeed
    self.pitch = clamp(self.pitch - dy * self.mouseSpeed, -85, 85)
  end
  target.ry = self.yaw

  -- a gentle bob while the player is moving on the ground
  local vx, _, vz = target:vel()
  local moving = math.sqrt(vx * vx + vz * vz)
  local bob = 0
  if moving > 0.5 and target:grounded() then bob = math.sin(time() * 12) * self.headBob end

  local x, y, z = target:worldPos()
  cam.pos(x, y + self.eyeHeight + bob, z)
  cam.angles(self.yaw, self.pitch)
end

return FirstPersonCamera
