-- @name Jump Boost
-- @category Pickups
-- @about Timed power-up: the player jumps higher for a few seconds (with a timer bar).
-- @needs a player whose jump script reads player.jumpPower or player.jumpBoost
--
-- How to use: attach to a small object. While active, player.jumpBoost is the multiplier
-- (1 when off), and player.jumpPower (if your player has one) is multiplied too and restored after.

local JumpBoost = {}

-- settings (change these)
JumpBoost.multiplier = 1.6
JumpBoost.duration = 8   -- seconds

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function JumpBoost:init()
  self.baseY = self.y
  self.t = 0
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- dt (delta time) is the seconds since the last frame.
function JumpBoost:update(dt)
  if not self.player then
    -- Hop up and down while waiting to be picked up.
    self.t = self.t + dt
    self.y = self.baseY + math.abs(math.sin(self.t * 4)) * 0.4
    return
  end
  self.timeLeft = self.timeLeft - dt
  if self.timeLeft <= 0 or not self.player.alive then
    self:finish()
  end
end

-- onEnter runs automatically when another object enters this trigger zone.
function JumpBoost:onEnter(player)
  if self.player or not isPlayer(player) then return end
  self.player = player
  self.timeLeft = self.duration
  self.visible = false
  player.jumpBoost = self.multiplier
  if type(player.jumpPower) == "number" then
    self.oldPower = player.jumpPower
    player.jumpPower = player.jumpPower * self.multiplier
  end
  synth("powerup") -- plays a built-in sound effect
end

function JumpBoost:finish()
  local player = self.player
  if player.alive then
    player.jumpBoost = 1
    if self.oldPower then player.jumpPower = self.oldPower end
  end
  self:destroy()
end

function JumpBoost:draw()
  if not self.player then return end
  local screenWidth = screen()
  text("JUMP", screenWidth - 70, 46, 11)
  bar(screenWidth - 70, 58, 60, 5, self.timeLeft / self.duration, 11, 1)
end

return JumpBoost
