-- @name Third-person player
-- @category Movement
-- @about Walk relative to the camera (W = away from the camera), turn smoothly, run and jump.
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to your player object and add a camera script such as
-- the orbit camera or follow camera. Shift (B) runs, Space (A) jumps.

local ThirdPersonPlayer = {}

-- settings (change these)
ThirdPersonPlayer.speed = 6
ThirdPersonPlayer.runSpeed = 10
ThirdPersonPlayer.jumpPower = 9
ThirdPersonPlayer.turnSpeed = 10    -- how quickly the body turns toward the walking direction
ThirdPersonPlayer.airControl = 0.6  -- 1 = steer fully in the air, 0 = no steering

function ThirdPersonPlayer:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
end

-- dt is the number of seconds since the last frame
function ThirdPersonPlayer:update(dt)
  -- move() returns left/right and forward/back input from -1 to 1
  local moveX, moveY = move()

  -- camera directions flattened onto the ground
  local forwardX, _, forwardZ = cam.forward()
  local flatLength = math.sqrt(forwardX * forwardX + forwardZ * forwardZ)
  if flatLength < 0.001 then forwardX, forwardZ, flatLength = 0, -1, 1 end
  forwardX, forwardZ = forwardX / flatLength, forwardZ / flatLength
  local rightX, rightZ = -forwardZ, forwardX

  -- btn("b") is true while Shift is held
  local speed = btn("b") and self.runSpeed or self.speed
  local wantX = (forwardX * moveY + rightX * moveX) * speed
  local wantZ = (forwardZ * moveY + rightZ * moveX) * speed

  local velX, _, velZ = self:vel()
  local blend = self:grounded() and 1 or self.airControl * math.min(1, dt * 10)
  -- nil in setVel keeps the current vertical velocity (gravity)
  self:setVel(lerp(velX, wantX, blend), nil, lerp(velZ, wantZ, blend))

  if math.abs(moveX) + math.abs(moveY) > 0.1 then
    local targetAngle = math.deg(math.atan(-wantX, -wantZ))
    local angleDiff = (targetAngle - self.ry + 540) % 360 - 180
    self.ry = self.ry + angleDiff * math.min(1, dt * self.turnSpeed)
  end

  -- btnp("a") is true on the single frame Space is pressed
  if btnp("a") and self:grounded() then
    self:setVel(nil, self.jumpPower, nil)
    synth("jump")
  end
end

return ThirdPersonPlayer
