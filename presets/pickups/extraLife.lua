-- @name Extra Life
-- @category Pickups
-- @about A rare 1-up: touching it adds 1 to the global lives (up to maxLives).
-- @needs nothing (it makes itself a trigger zone); pairs well with Lives Counter
--
-- How to use: attach to a small object, a green sphere or heart model works well.

local ExtraLife = {}

-- settings (change these)
ExtraLife.amount = 1
ExtraLife.maxLives = 9
ExtraLife.startLives = 3   -- used if nothing has set lives yet

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

function ExtraLife:init()
  self.baseY = self.y
  self.t = 0
  self:body("static", { sensor = true })
end

function ExtraLife:update(dt)
  self.t = self.t + dt
  -- a "heartbeat" glow (changing scale would rebuild the trigger every frame)
  self.emissive = math.max(math.sin(self.t * 6), 0) * 0.7
  self.ry = self.ry + 60 * dt
  self.y = self.baseY + math.sin(self.t * 2) * 0.15
end

function ExtraLife:onEnter(p)
  if self.taken or not isPlayer(p) then return end
  self.taken = true
  lives = math.min((lives or self.startLives) + self.amount, self.maxLives)
  synth("powerup", { freq = "C6" })
  self:destroy()
end

return ExtraLife
