-- @name Top-down player
-- @category Movement
-- @about Walk in 8 directions on the ground with WASD/arrows or the left stick, turning to face where you go.
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to your player object. W always moves toward -Z (up the
-- screen with the top-down camera). Hold Shift (B) to run.

local TopDownPlayer = {}

-- settings (change these)
TopDownPlayer.speed = 6         -- walking speed
TopDownPlayer.runSpeed = 10     -- speed while holding B (Shift)
TopDownPlayer.acceleration = 50 -- how quickly it speeds up and stops
TopDownPlayer.turnSpeed = 12    -- how quickly it turns to face the movement

function TopDownPlayer:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
  self.moveX, self.moveZ = 0, 0
end

-- dt is the number of seconds since the last frame
function TopDownPlayer:update(dt)
  -- move() returns left/right and forward/back input from -1 to 1
  local moveX, moveY = move()
  local length = math.sqrt(moveX * moveX + moveY * moveY)
  if length > 1 then moveX, moveY = moveX / length, moveY / length end

  -- btn("b") is true while Shift is held
  local topSpeed = btn("b") and self.runSpeed or self.speed
  local step = self.acceleration * dt
  self.moveX = approach(self.moveX, moveX * topSpeed, step)
  self.moveZ = approach(self.moveZ, -moveY * topSpeed, step)
  -- nil in setVel keeps the current vertical velocity (gravity)
  self:setVel(self.moveX, nil, self.moveZ)

  -- turn smoothly toward the direction we are moving
  if length > 0.1 then
    local targetAngle = math.deg(math.atan(-moveX, moveY))
    local angleDiff = (targetAngle - self.ry + 540) % 360 - 180
    self.ry = self.ry + angleDiff * math.min(1, dt * self.turnSpeed)
  end
end

return TopDownPlayer
