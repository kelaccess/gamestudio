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

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function ExtraLife:init()
  self.baseY = self.y
  self.t = 0
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- dt (delta time) is the seconds since the last frame, keeping movement smooth at any frame rate.
function ExtraLife:update(dt)
  self.t = self.t + dt
  -- A "heartbeat" glow (changing scale would rebuild the trigger every frame).
  self.emissive = math.max(math.sin(self.t * 6), 0) * 0.7
  self.ry = self.ry + 60 * dt
  self.y = self.baseY + math.sin(self.t * 2) * 0.15
end

-- onEnter runs automatically when another object enters this trigger zone.
function ExtraLife:onEnter(player)
  if self.taken or not isPlayer(player) then return end
  self.taken = true
  -- lives is a global number shared with Lives Counter, Health, and Kill Zone.
  lives = math.min((lives or self.startLives) + self.amount, self.maxLives)
  synth("powerup", { freq = "C6" }) -- plays a built-in sound effect
  self:destroy()
end

return ExtraLife
