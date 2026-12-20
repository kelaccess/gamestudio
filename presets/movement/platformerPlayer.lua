-- @name Platformer player
-- @category Movement
-- @about Side-view runner: A/D or arrows to run, Space to jump, with coyote time and jump buffering.
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to your player object. It runs left and right along X and
-- stays on its starting Z line, like a classic 2D platformer. Pair it with the
-- side-scroller camera. Change the settings below.

local PlatformerPlayer = {}

-- settings (change these)
PlatformerPlayer.speed = 7          -- running speed
PlatformerPlayer.acceleration = 40  -- how fast it reaches full speed (higher = snappier)
PlatformerPlayer.jumpPower = 10     -- upward speed of a jump
PlatformerPlayer.coyoteTime = 0.12  -- seconds you can still jump after running off a ledge
PlatformerPlayer.jumpBuffer = 0.12  -- seconds a jump press is remembered before landing
PlatformerPlayer.shortHop = 0.5     -- releasing jump early cuts the jump to this fraction

function PlatformerPlayer:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
  self.lineZ = self.z
  self.coyote = 0
  self.buffer = 0
end

-- dt is the number of seconds since the last frame
function PlatformerPlayer:update(dt)
  local velX, velY = self:vel()
  -- move() returns left/right input from -1 to 1 as its first value
  local moveX = move()

  -- run with smooth acceleration; approach() prevents overshooting the target speed
  velX = approach(velX, moveX * self.speed, self.acceleration * dt)
  if moveX > 0.1 then self.ry = -90 elseif moveX < -0.1 then self.ry = 90 end

  -- coyote time: count down after leaving the ground
  if self:grounded() then self.coyote = self.coyoteTime else self.coyote = self.coyote - dt end

  -- jump buffer: remember the press for a short moment; btnp("a") is Space just pressed
  if btnp("a") then self.buffer = self.jumpBuffer else self.buffer = self.buffer - dt end

  if self.buffer > 0 and self.coyote > 0 then
    velY = self.jumpPower
    self.buffer, self.coyote = 0, 0
    self.jumping = true
    synth("jump")
  end

  -- let go of jump early for a smaller hop; btn("a") is Space held
  if self.jumping and not btn("a") and velY > 0 then
    velY = velY * self.shortHop
    self.jumping = false
  end
  if velY <= 0 then self.jumping = false end

  self:setVel(velX, velY, 0)
  if math.abs(self.z - self.lineZ) > 0.01 then self.z = self.lineZ end
end

return PlatformerPlayer
