-- @name Coin
-- @category Pickups
-- @about Spins and bobs; touching it adds 1 to the global score and plays a sound.
-- @needs nothing (it makes itself a trigger zone)
--
-- How to use: attach to any small object. Change the settings below.
-- The coin tags itself "coin" (if it has no tag) so a Magnet can find it.

local Coin = {}

-- settings (change these)
Coin.value = 1         -- points added to score
Coin.spinSpeed = 180   -- degrees per second
Coin.bobHeight = 0.15  -- how far it floats up and down
Coin.bobSpeed = 3
Coin.sound = "coin"

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function Coin:init()
  -- score is a global number shared across all scripts (such as Score Display).
  score = score or 0
  if self.tag == "" then self.tag = "coin" end
  self.baseY = self.y
  self.t = rnd(6)  -- random start so coins don't bob in sync
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- dt (delta time) is the seconds since the last frame, keeping movement smooth at any frame rate.
function Coin:update(dt)
  self.t = self.t + dt
  self.ry = self.ry + self.spinSpeed * dt
  self.y = self.baseY + math.sin(self.t * self.bobSpeed) * self.bobHeight
end

-- onEnter runs automatically when another object enters this trigger zone.
function Coin:onEnter(other)
  if self.collected or not isPlayer(other) then return end
  self.collected = true
  score = (score or 0) + self.value
  synth(self.sound) -- plays a built-in sound effect
  self:destroy()
end

return Coin
