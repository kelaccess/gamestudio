-- @name Blinker
-- @category Effects
-- @about Switches the object on and off over and over, like a warning light.
-- @needs nothing
--
-- How to use: attach to any object. Change how long it stays on and off below.
-- Only the look blinks; a physics body stays solid.

local Blinker = {}

-- settings (change these)
Blinker.onTime = 0.5    -- seconds visible
Blinker.offTime = 0.5   -- seconds hidden
Blinker.beep = false    -- true = a little beep each time it turns on

function Blinker:init()
  self.timer = 0
  self.visible = true
end

function Blinker:update(dt)
  -- dt is the seconds since the last frame, so timers run at real-world speed
  self.timer = self.timer + dt
  local waitTime = self.visible and self.onTime or self.offTime
  if self.timer >= waitTime then
    self.timer = self.timer - waitTime
    self.visible = not self.visible
    if self.visible and self.beep then synth("blip") end
  end
end

return Blinker
