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

-- dt is the number of seconds since the last frame
function FirstPersonPlayer:update(dt)
  -- mbtnp(1) is true on the single frame the left mouse button is clicked
  if mbtnp(1) and not mouseLocked() then lockMouse(true) end

  -- look around
  if mouseLocked() or pads() > 0 then
    -- look() returns mouse or right-stick movement since the last frame
    local lookX, lookY = look()
    if self.invertY then lookY = -lookY end
    self.yaw = self.yaw - lookX * self.mouseSpeed
    self.pitch = clamp(self.pitch - lookY * self.mouseSpeed, -85, 85)
  end
  self.ry = self.yaw

  -- walk relative to where we look; move() returns input from -1 to 1
  local moveX, moveY = move()
  local yawRad = math.rad(self.yaw)
  local forwardX, forwardZ = -math.sin(yawRad), -math.cos(yawRad)
  local rightX, rightZ = math.cos(yawRad), -math.sin(yawRad)
  -- btn("b") is true while Shift is held
  local speed = btn("b") and self.runSpeed or self.speed
  -- nil in setVel keeps the current velocity on that axis
  self:setVel((forwardX * moveY + rightX * moveX) * speed, nil, (forwardZ * moveY + rightZ * moveX) * speed)

  -- btnp("a") is true on the single frame Space is pressed
  if btnp("a") and self:grounded() then
    self:setVel(nil, self.jumpPower, nil)
  end

  -- put the camera in our head
  local posX, posY, posZ = self:worldPos()
  cam.pos(posX, posY + self.eyeHeight, posZ)
  cam.angles(self.yaw, self.pitch)
end

return FirstPersonPlayer
