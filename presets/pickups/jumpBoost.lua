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

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

function JumpBoost:init()
  self.baseY = self.y
  self.t = 0
  self:body("static", { sensor = true })
end

function JumpBoost:update(dt)
  if not self.player then
    -- hop up and down while waiting to be picked up
    self.t = self.t + dt
    self.y = self.baseY + math.abs(math.sin(self.t * 4)) * 0.4
    return
  end
  self.timeLeft = self.timeLeft - dt
  if self.timeLeft <= 0 or not self.player.alive then
    self:finish()
  end
end

function JumpBoost:onEnter(p)
  if self.player or not isPlayer(p) then return end
  self.player = p
  self.timeLeft = self.duration
  self.visible = false
  p.jumpBoost = self.multiplier
  if type(p.jumpPower) == "number" then
    self.oldPower = p.jumpPower
    p.jumpPower = p.jumpPower * self.multiplier
  end
  synth("powerup")
end

function JumpBoost:finish()
  local p = self.player
  if p.alive then
    p.jumpBoost = 1
    if self.oldPower then p.jumpPower = self.oldPower end
  end
  self:destroy()
end

function JumpBoost:draw()
  if not self.player then return end
  local w = screen()
  text("JUMP", w - 70, 46, 11)
  bar(w - 70, 58, 60, 5, self.timeLeft / self.duration, 11, 1)
end

return JumpBoost
