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

function TopDownPlayer:update(dt)
  local mx, my = move()
  local len = math.sqrt(mx * mx + my * my)
  if len > 1 then mx, my = mx / len, my / len end

  local top = btn("b") and self.runSpeed or self.speed
  local step = self.acceleration * dt
  self.moveX = approach(self.moveX, mx * top, step)
  self.moveZ = approach(self.moveZ, -my * top, step)
  self:setVel(self.moveX, nil, self.moveZ)

  -- turn smoothly toward the direction we are moving
  if len > 0.1 then
    local want = math.deg(math.atan(-mx, my))
    local diff = (want - self.ry + 540) % 360 - 180
    self.ry = self.ry + diff * math.min(1, dt * self.turnSpeed)
  end
end

return TopDownPlayer
