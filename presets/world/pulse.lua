-- @name Pulse
-- @category Effects
-- @about Grows and shrinks smoothly, like a heartbeat or a glowing power-up.
-- @needs nothing
--
-- How to use: attach to any object. Best on objects without a physics body
-- (changing the size of a body rebuilds its collider every frame).

local Pulse = {}

-- settings (change these)
Pulse.amount = 0.2      -- 0.2 = grows up to 20% bigger and 20% smaller
Pulse.speed = 2         -- pulses per second
Pulse.glow = true       -- also brighten the glow while it is big

function Pulse:init()
  self.baseX, self.baseY, self.baseZ = self.sx, self.sy, self.sz
  self.baseGlow = self.emissive
  self.wave = 0
end

function Pulse:update(dt)
  -- dt is the seconds since the last frame; math.sin makes a smooth wave between -1 and 1
  self.wave = self.wave + dt * self.speed * 6.28
  local waveValue = math.sin(self.wave)
  local scaleFactor = 1 + waveValue * self.amount
  self.sx = self.baseX * scaleFactor
  self.sy = self.baseY * scaleFactor
  self.sz = self.baseZ * scaleFactor
  if self.glow then
    -- clamp keeps the glow value safely between 0 and 1
    self.emissive = clamp(self.baseGlow + waveValue * 0.3, 0, 1)
  end
end

return Pulse
