-- @name Speed Boost
-- @category Pickups
-- @about Timed power-up: makes the player faster for a few seconds and shows a timer bar.
-- @needs a player whose movement script reads player.speed or player.speedBoost
--
-- How to use: attach to a small object. While active, player.speedBoost is the multiplier
-- (1 when off), and player.speed (if your player has one) is multiplied too and restored after.

local SpeedBoost = {}

-- settings (change these)
SpeedBoost.multiplier = 1.8
SpeedBoost.duration = 5   -- seconds

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function SpeedBoost:init()
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- dt (delta time) is the seconds since the last frame.
function SpeedBoost:update(dt)
  if not self.player then
    self.ry = self.ry + 90 * dt
    return
  end
  self.timeLeft = self.timeLeft - dt
  if self.timeLeft <= 0 or not self.player.alive then
    self:finish()
  end
end

-- onEnter runs automatically when another object enters this trigger zone.
function SpeedBoost:onEnter(player)
  if self.player or not isPlayer(player) then return end
  self.player = player
  self.timeLeft = self.duration
  self.visible = false
  player.speedBoost = self.multiplier
  if type(player.speed) == "number" then
    self.oldSpeed = player.speed
    player.speed = player.speed * self.multiplier
  end
  synth("powerup") -- plays a built-in sound effect
end

function SpeedBoost:finish()
  local player = self.player
  if player.alive then
    player.speedBoost = 1
    if self.oldSpeed then player.speed = self.oldSpeed end
  end
  self:destroy()
end

function SpeedBoost:draw()
  if not self.player then return end
  local screenWidth = screen()
  text("SPEED", screenWidth - 70, 26, 12)
  bar(screenWidth - 70, 38, 60, 5, self.timeLeft / self.duration, 12, 1)
end

return SpeedBoost
