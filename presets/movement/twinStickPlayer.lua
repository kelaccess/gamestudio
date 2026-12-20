-- @name Twin-stick player
-- @category Movement
-- @about Move with WASD or the left stick and aim separately with the mouse or the right stick.
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to your player object and use a top-down camera. The
-- player always faces where you aim. Other scripts can read self.aimX and
-- self.aimZ (a direction on the ground) to know where to shoot.

local TwinStickPlayer = {}

-- settings (change these)
TwinStickPlayer.speed = 7         -- moving speed
TwinStickPlayer.stickDeadzone = 0.3 -- ignore tiny right stick movements

function TwinStickPlayer:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
  self.aimX, self.aimZ = 0, -1
end

-- dt is the number of seconds since the last frame
function TwinStickPlayer:update(dt)
  -- move() returns left/right and forward/back input from -1 to 1
  local moveX, moveY = move()
  local length = math.sqrt(moveX * moveX + moveY * moveY)
  if length > 1 then moveX, moveY = moveX / length, moveY / length end
  -- nil in setVel keeps the current vertical velocity (gravity)
  self:setVel(moveX * self.speed, nil, -moveY * self.speed)

  -- aim with the right stick if it is pushed, otherwise with the mouse
  local stickX, stickY = padAxis("rx"), padAxis("ry")
  if stickX * stickX + stickY * stickY > self.stickDeadzone * self.stickDeadzone then
    self.aimX, self.aimZ = stickX, stickY
  else
    local posX, posY, posZ = self:worldPos()
    local screenX, screenY = worldToScreen(posX, posY, posZ)
    if screenX then
      local mouseX, mouseY = mouse()
      local deltaX, deltaY = mouseX - screenX, mouseY - screenY
      if deltaX * deltaX + deltaY * deltaY > 4 then self.aimX, self.aimZ = deltaX, deltaY end
    end
  end

  local aimLength = math.sqrt(self.aimX * self.aimX + self.aimZ * self.aimZ)
  if aimLength > 0 then
    self.aimX, self.aimZ = self.aimX / aimLength, self.aimZ / aimLength
    self.ry = math.deg(math.atan(-self.aimX, -self.aimZ))
  end
end

return TwinStickPlayer
