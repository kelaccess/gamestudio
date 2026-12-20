-- @name Auto Runner
-- @category Movement
-- @about [Beta, untested] Runs forward on its own; the player only steers left/right and jumps (endless-runner style).
-- @needs a dynamic body (the script adds one if missing)
--
-- How to use: attach to the player object and point a Follow Camera at it.
-- Forward is -Z. Left/right steer, the "a" button (Space / Z / pad A) jumps.

local AutoRunner = {}

-- settings (change these)
AutoRunner.runSpeed = 8      -- forward speed
AutoRunner.steerSpeed = 6    -- sideways speed
AutoRunner.jumpPower = 8
AutoRunner.speedUp = 0.1     -- extra forward speed per second (0 = constant)
AutoRunner.sound = "jump"

function AutoRunner:init()
  if not self.body then
    self:body("dynamic")
  end
  self.speed = self.runSpeed
end

function AutoRunner:update(dt)
  self.speed = self.speed + self.speedUp * dt
  local steer = 0
  if btn("left") then steer = steer - 1 end
  if btn("right") then steer = steer + 1 end
  local up = nil -- nil keeps the current fall/jump speed
  if btnp("a") and self:grounded() then
    up = self.jumpPower
    sfx(self.sound, 0.6)
  end
  self:setVel(steer * self.steerSpeed, up, -self.speed)
end

return AutoRunner
