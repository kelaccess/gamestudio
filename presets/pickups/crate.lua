-- @name Breakable Crate
-- @category Game logic
-- @about A physics crate that shatters into small flying pieces when hit hard or damaged.
-- @needs nothing
--
-- How to use: attach to a box. It breaks when something slams into it faster than
-- breakSpeed, or when another script calls crate:damage(n) enough times.
-- Set dropScore to give points when it breaks.

local Crate = {}

-- settings (change these)
Crate.hits = 3          -- damage needed to break it
Crate.breakSpeed = 12   -- impact speed that breaks it at once
Crate.pieces = 8
Crate.pieceLife = 2     -- seconds before the pieces vanish
Crate.dropScore = 0

function Crate:init()
  self:body("dynamic", { mass = 2 })
end

function Crate:damage(n)
  if self.broken then return end
  self.hp = (self.hp or self.hits) - (n or 1)
  synth("hit")
  if self.hp <= 0 then self:shatter() end
end

function Crate:shatter()
  self.broken = true
  self.bits = {}
  local x, y, z = self:worldPos()
  local size = self.sx * 0.35
  for i = 1, self.pieces do
    local bit = spawn("cube", {
      x = x + rnd(self.sx) - self.sx / 2, y = y + rnd(self.sy) - self.sy / 2, z = z + rnd(self.sz) - self.sz / 2,
      scale = size, color = self.color, texture = self.texture, body = "dynamic",
    })
    bit:impulse(rnd(6) - 3, 3 + rnd(4), rnd(6) - 3)
    self.bits[i] = bit
  end
  if self.dropScore > 0 then score = (score or 0) + self.dropScore end
  synth("explode")
  -- hide the crate and stop it colliding; it stays around to clean up the pieces
  self.visible = false
  self:body("static", { sensor = true })
  self.timer = self.pieceLife
end

function Crate:update(dt)
  if self.broken then
    self.timer = self.timer - dt
    if self.timer <= 0 then
      for _, bit in ipairs(self.bits) do
        if bit.alive then bit:destroy() end
      end
      self:destroy()
    end
    return
  end
  -- break when something fast slams into it (the crate falling on its own does not count)
  for _, other in ipairs(self:touching()) do
    local vx, vy, vz = other:vel()
    if math.sqrt(vx * vx + vy * vy + vz * vz) > self.breakSpeed then
      self:shatter()
      return
    end
  end
end

return Crate
