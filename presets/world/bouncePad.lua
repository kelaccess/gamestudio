-- @name Bounce pad
-- @category World
-- @about A trampoline: anything that lands on top gets launched into the air.
-- @needs nothing (it gives itself a static body)
--
-- How to use: attach to a flat box or cylinder. Raise power for higher jumps.

local BouncePad = {}

-- settings (change these)
BouncePad.power = 18         -- upward speed given to whatever lands on it
BouncePad.cooldown = 0.25    -- seconds before it can launch again
BouncePad.sound = true

function BouncePad:init()
  self:body("static")
  self.wait = 0
  self.flash = 0
end

function BouncePad:update(dt)
  -- dt is the seconds since the last frame
  self.wait = self.wait - dt
  if self.wait <= 0 then
    local launched = false
    for _, other in ipairs(self:touching()) do
      local _, otherY = other:worldPos()
      if otherY > self.y then
        -- Passing nil keeps the object's X and Z velocity unchanged
        other:setVel(nil, self.power, nil)
        launched = true
      end
    end
    if launched then
      self.wait = self.cooldown
      self.flash = 1
      if self.sound then synth("jump", { freq = 180 }) end
    end
  end
  -- Fade out the flash glow smoothly
  self.flash = math.max(0, self.flash - dt * 5)
  self.emissive = self.flash * 0.6
end

return BouncePad
