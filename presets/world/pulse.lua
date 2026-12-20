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
  self.wave = self.wave + dt * self.speed * 6.28
  local s = math.sin(self.wave)
  local k = 1 + s * self.amount
  self.sx = self.baseX * k
  self.sy = self.baseY * k
  self.sz = self.baseZ * k
  if self.glow then
    self.emissive = clamp(self.baseGlow + s * 0.3, 0, 1)
  end
end

return Pulse
