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

function TwinStickPlayer:update(dt)
  local mx, my = move()
  local len = math.sqrt(mx * mx + my * my)
  if len > 1 then mx, my = mx / len, my / len end
  self:setVel(mx * self.speed, nil, -my * self.speed)

  -- aim with the right stick if it is pushed, otherwise with the mouse
  local rx, ry = padAxis("rx"), padAxis("ry")
  if rx * rx + ry * ry > self.stickDeadzone * self.stickDeadzone then
    self.aimX, self.aimZ = rx, ry
  else
    local x, y, z = self:worldPos()
    local sx, sy = worldToScreen(x, y, z)
    if sx then
      local mouseX, mouseY = mouse()
      local dx, dy = mouseX - sx, mouseY - sy
      if dx * dx + dy * dy > 4 then self.aimX, self.aimZ = dx, dy end
    end
  end

  local aimLen = math.sqrt(self.aimX * self.aimX + self.aimZ * self.aimZ)
  if aimLen > 0 then
    self.aimX, self.aimZ = self.aimX / aimLen, self.aimZ / aimLen
    self.ry = math.deg(math.atan(-self.aimX, -self.aimZ))
  end
end

return TwinStickPlayer
