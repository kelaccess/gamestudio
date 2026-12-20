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

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

function SpeedBoost:init()
  self:body("static", { sensor = true })
end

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

function SpeedBoost:onEnter(p)
  if self.player or not isPlayer(p) then return end
  self.player = p
  self.timeLeft = self.duration
  self.visible = false
  p.speedBoost = self.multiplier
  if type(p.speed) == "number" then
    self.oldSpeed = p.speed
    p.speed = p.speed * self.multiplier
  end
  synth("powerup")
end

function SpeedBoost:finish()
  local p = self.player
  if p.alive then
    p.speedBoost = 1
    if self.oldSpeed then p.speed = self.oldSpeed end
  end
  self:destroy()
end

function SpeedBoost:draw()
  if not self.player then return end
  local w = screen()
  text("SPEED", w - 70, 26, 12)
  bar(w - 70, 38, 60, 5, self.timeLeft / self.duration, 12, 1)
end

return SpeedBoost
