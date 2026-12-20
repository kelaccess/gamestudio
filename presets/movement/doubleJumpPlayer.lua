-- @name Double jump player
-- @category Movement
-- @about Walks relative to the camera and can jump again in mid-air (or more times, if you like).
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to your player object. Space (A) jumps; press it again
-- in the air for extra jumps. Set airJumps to 2 for a triple jump.

local DoubleJumpPlayer = {}

-- settings (change these)
DoubleJumpPlayer.speed = 6
DoubleJumpPlayer.jumpPower = 9
DoubleJumpPlayer.airJumpPower = 8  -- strength of the jumps in the air
DoubleJumpPlayer.airJumps = 1      -- extra jumps allowed before landing
DoubleJumpPlayer.spin = true       -- do a little flip on air jumps

function DoubleJumpPlayer:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
  self.jumpsLeft = self.airJumps
  self.flip = 0
end

-- dt is the number of seconds since the last frame
function DoubleJumpPlayer:update(dt)
  -- move() returns left/right and forward/back input from -1 to 1
  local moveX, moveY = move()
  local forwardX, _, forwardZ = cam.forward()
  local flatLength = math.sqrt(forwardX * forwardX + forwardZ * forwardZ)
  if flatLength < 0.001 then forwardX, forwardZ, flatLength = 0, -1, 1 end
  forwardX, forwardZ = forwardX / flatLength, forwardZ / flatLength
  local wantX = forwardX * moveY - forwardZ * moveX
  local wantZ = forwardZ * moveY + forwardX * moveX

  -- nil in setVel keeps the current velocity on that axis
  self:setVel(wantX * self.speed, nil, wantZ * self.speed)
  if math.abs(moveX) + math.abs(moveY) > 0.1 then
    self.ry = math.deg(math.atan(-wantX, -wantZ))
  end

  local onGround = self:grounded()
  if onGround then self.jumpsLeft = self.airJumps end

  -- btnp("a") is true on the single frame Space is pressed
  if btnp("a") then
    if onGround then
      self:setVel(nil, self.jumpPower, nil)
      synth("jump")
    elseif self.jumpsLeft > 0 then
      self.jumpsLeft = self.jumpsLeft - 1
      self:setVel(nil, self.airJumpPower, nil)
      synth("jump", { freq = 500 })
      if self.spin then self.flip = 360 end
    end
  end

  -- the flip only changes how the player looks, then settles back upright
  if self.flip > 0 then
    self.flip = math.max(0, self.flip - 900 * dt)
    self.rx = self.flip
  end
end

return DoubleJumpPlayer
