-- @name Jump pad
-- @category Movement
-- @about Launches anything with a body high into the air (and optionally forward) when it touches the pad.
-- @needs a body on the pad: a static body, or a trigger zone (static body with "sensor" ticked)
--
-- How to use: attach to a flat cube or cylinder on the ground. To launch
-- things forward too, set `forwardPower`; "forward" is the pad's -Z side.

local JumpPad = {}

-- settings (change these)
JumpPad.launchPower = 18   -- upward speed given to whatever touches the pad
JumpPad.forwardPower = 0   -- extra speed toward the pad's front
JumpPad.cooldown = 0.3     -- seconds before the same pad can fire again

function JumpPad:init()
  self.ready = 0
end

function JumpPad:launch(other)
  -- forward() returns the direction the pad faces (-Z)
  local forwardX, _, forwardZ = self:forward()
  other:setVel(forwardX * self.forwardPower, self.launchPower, forwardZ * self.forwardPower)
  synth("jump", { freq = 200 })
end

-- trigger zones report visitors here
function JumpPad:onEnter(other)
  self:launch(other)
end

-- solid pads use touching instead; dt is seconds since the last frame
function JumpPad:update(dt)
  self.ready = self.ready - dt
  if self.ready > 0 then return end
  for _, other in ipairs(self:touching()) do
    local _, velY = other:vel()
    if velY <= 0.5 then
      self:launch(other)
      self.ready = self.cooldown
    end
  end
end

return JumpPad
