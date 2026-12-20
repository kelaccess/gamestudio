-- @name Spinner
-- @category Effects
-- @about Spins the object around forever. Good for coins, fans, signs and windmills.
-- @needs nothing
--
-- How to use: attach to any object. Set the spin speed for each axis below
-- (degrees per second, negative numbers spin the other way).

local Spinner = {}

-- settings (change these)
Spinner.spinX = 0    -- tumble forward/back
Spinner.spinY = 90   -- turn around like a coin on a table
Spinner.spinZ = 0    -- roll sideways

function Spinner:update(dt)
  -- dt is the seconds since the last frame, so spin speed stays consistent
  self.rx = self.rx + self.spinX * dt
  self.ry = self.ry + self.spinY * dt
  self.rz = self.rz + self.spinZ * dt
end

return Spinner
