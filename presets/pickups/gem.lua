-- @name Gem
-- @category Pickups
-- @about A glowing, tumbling gem worth more than a coin (adds 5 to the global score).
-- @needs nothing (it makes itself a trigger zone)
--
-- How to use: attach to a small object (a crystal model or a sphere looks nice).

local Gem = {}

-- settings (change these)
Gem.value = 5
Gem.spinSpeed = 120
Gem.glow = 0.6        -- 0 = no glow, 1 = fully lit
Gem.withLight = true  -- add a small coloured light around it

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function Gem:init()
  -- score is a global number shared across all scripts.
  score = score or 0
  if self.tag == "" then self.tag = "coin" end -- magnets pull gems too
  self.baseY = self.y
  self.t = rnd(6)
  self.emissive = self.glow
  if self.withLight then self:light(self.color, 4, 1) end
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- dt (delta time) is the seconds since the last frame, keeping movement smooth at any frame rate.
function Gem:update(dt)
  self.t = self.t + dt
  self.ry = self.ry + self.spinSpeed * dt
  self.rz = math.sin(self.t * 2) * 15
  self.y = self.baseY + math.sin(self.t * 2.5) * 0.2
end

-- onEnter runs automatically when another object enters this trigger zone.
function Gem:onEnter(other)
  if self.collected or not isPlayer(other) then return end
  self.collected = true
  score = (score or 0) + self.value
  synth("coin", { freq = "E6" }) -- plays a built-in sound effect
  self:destroy()
end

return Gem
