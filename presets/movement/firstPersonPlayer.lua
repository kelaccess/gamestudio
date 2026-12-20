-- @name First-person player
-- @category Movement
-- @about Complete FPS controls: mouse look, WASD to walk, Shift to run, Space to jump.
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to your player object. It drives the camera itself, so
-- do not add another camera script. Click the game to capture the mouse
-- (Esc releases it). The right stick also looks around.

local FirstPersonPlayer = {}

-- settings (change these)
FirstPersonPlayer.speed = 6
FirstPersonPlayer.runSpeed = 10
FirstPersonPlayer.jumpPower = 8
FirstPersonPlayer.eyeHeight = 0.7     -- camera height above the object's centre
FirstPersonPlayer.mouseSpeed = 0.15   -- look sensitivity
FirstPersonPlayer.invertY = false

function FirstPersonPlayer:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
  self.yaw = self.ry
  self.pitch = 0
  self.visible = false -- hide our own body so it does not block the view
end

function FirstPersonPlayer:update(dt)
  if mbtnp(1) and not mouseLocked() then lockMouse(true) end

  -- look around
  if mouseLocked() or pads() > 0 then
    local dx, dy = look()
    if self.invertY then dy = -dy end
    self.yaw = self.yaw - dx * self.mouseSpeed
    self.pitch = clamp(self.pitch - dy * self.mouseSpeed, -85, 85)
  end
  self.ry = self.yaw

  -- walk relative to where we look
  local mx, my = move()
  local yawRad = math.rad(self.yaw)
  local fx, fz = -math.sin(yawRad), -math.cos(yawRad)
  local rx, rz = math.cos(yawRad), -math.sin(yawRad)
  local speed = btn("b") and self.runSpeed or self.speed
  self:setVel((fx * my + rx * mx) * speed, nil, (fz * my + rz * mx) * speed)

  if btnp("a") and self:grounded() then
    self:setVel(nil, self.jumpPower, nil)
  end

  -- put the camera in our head
  local x, y, z = self:worldPos()
  cam.pos(x, y + self.eyeHeight, z)
  cam.angles(self.yaw, self.pitch)
end

return FirstPersonPlayer
