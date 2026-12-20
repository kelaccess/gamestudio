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

function DoubleJumpPlayer:update(dt)
  local mx, my = move()
  local fx, _, fz = cam.forward()
  local flat = math.sqrt(fx * fx + fz * fz)
  if flat < 0.001 then fx, fz, flat = 0, -1, 1 end
  fx, fz = fx / flat, fz / flat
  local wantX, wantZ = fx * my - fz * mx, fz * my + fx * mx

  self:setVel(wantX * self.speed, nil, wantZ * self.speed)
  if math.abs(mx) + math.abs(my) > 0.1 then
    self.ry = math.deg(math.atan(-wantX, -wantZ))
  end

  local onGround = self:grounded()
  if onGround then self.jumpsLeft = self.airJumps end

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
