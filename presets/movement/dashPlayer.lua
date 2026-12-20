-- @name Dash player
-- @category Movement
-- @about Walks relative to the camera and dashes a short burst forward with Shift (B), with a cooldown.
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to your player object. Space jumps, Shift dashes in the
-- direction you are moving (or facing). You get one dash in the air until you land.
-- Other scripts can check self.dashing to make the player invincible during a dash.

local DashPlayer = {}

-- settings (change these)
DashPlayer.speed = 6
DashPlayer.jumpPower = 9
DashPlayer.dashSpeed = 22    -- speed during the dash
DashPlayer.dashTime = 0.18   -- how long one dash lasts, in seconds
DashPlayer.cooldown = 0.6    -- wait before the next dash

function DashPlayer:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
  self.dashLeft = 0
  self.dashWait = 0
  self.airDash = true
  self.dashing = false
end

-- dt is the number of seconds since the last frame
function DashPlayer:update(dt)
  -- move() returns left/right and forward/back input from -1 to 1
  local moveX, moveY = move()
  local forwardX, _, forwardZ = cam.forward()
  local flatLength = math.sqrt(forwardX * forwardX + forwardZ * forwardZ)
  if flatLength < 0.001 then forwardX, forwardZ, flatLength = 0, -1, 1 end
  forwardX, forwardZ = forwardX / flatLength, forwardZ / flatLength
  local wantX = forwardX * moveY - forwardZ * moveX
  local wantZ = forwardZ * moveY + forwardX * moveX

  if self:grounded() then self.airDash = true end
  self.dashWait = self.dashWait - dt

  -- btnp("b") is true on the single frame Shift is pressed
  if btnp("b") and self.dashWait <= 0 and self.airDash then
    if math.abs(wantX) + math.abs(wantZ) < 0.1 then
      wantX, _, wantZ = self:forward()
    end
    local length = math.sqrt(wantX * wantX + wantZ * wantZ)
    self.dashX, self.dashZ = wantX / length, wantZ / length
    self.dashLeft = self.dashTime
    self.dashWait = self.cooldown
    if not self:grounded() then self.airDash = false end
    synth("laser")
  end

  self.dashing = self.dashLeft > 0
  if self.dashing then
    self.dashLeft = self.dashLeft - dt
    self:setVel(self.dashX * self.dashSpeed, 0, self.dashZ * self.dashSpeed)
    return
  end

  -- nil in setVel keeps the current velocity on that axis
  self:setVel(wantX * self.speed, nil, wantZ * self.speed)
  if math.abs(moveX) + math.abs(moveY) > 0.1 then
    self.ry = math.deg(math.atan(-wantX, -wantZ))
  end
  -- btnp("a") is true on the single frame Space is pressed
  if btnp("a") and self:grounded() then self:setVel(nil, self.jumpPower, nil) end
end

return DashPlayer
