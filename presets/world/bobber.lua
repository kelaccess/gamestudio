-- @name Bobber
-- @category Effects
-- @about Floats gently up and down around its starting height.
-- @needs nothing
--
-- How to use: attach to any object (pickups, boats, floating islands).
-- Several bobbers start at random points of the wave so they don't move in sync.

local Bobber = {}

-- settings (change these)
Bobber.height = 0.3     -- how far it moves up and down from the start
Bobber.speed = 1.5      -- bobs per second (roughly)
Bobber.randomStart = true

function Bobber:init()
  self.baseY = self.y
  self.wave = self.randomStart and rnd(6.28) or 0
end

function Bobber:update(dt)
  -- dt is the seconds since the last frame; math.sin makes a smooth wave between -1 and 1
  self.wave = self.wave + dt * self.speed * 3.14
  self.y = self.baseY + math.sin(self.wave) * self.height
end

return Bobber
