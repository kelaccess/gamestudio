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
  -- A dynamic body falls with gravity and can be pushed or slammed into.
  self:body("dynamic", { mass = 2 })
end

function Crate:damage(amount)
  if self.broken then return end
  self.hp = (self.hp or self.hits) - (amount or 1)
  synth("hit") -- plays a built-in sound effect
  if self.hp <= 0 then self:shatter() end
end

function Crate:shatter()
  self.broken = true
  self.bits = {}
  local posX, posY, posZ = self:worldPos()
  local pieceSize = self.sx * 0.35
  for index = 1, self.pieces do
    local piece = spawn("cube", {
      x = posX + rnd(self.sx) - self.sx / 2, y = posY + rnd(self.sy) - self.sy / 2, z = posZ + rnd(self.sz) - self.sz / 2,
      scale = pieceSize, color = self.color, texture = self.texture, body = "dynamic",
    })
    piece:impulse(rnd(6) - 3, 3 + rnd(4), rnd(6) - 3)
    self.bits[index] = piece
  end
  -- score is a global number shared across all scripts.
  if self.dropScore > 0 then score = (score or 0) + self.dropScore end
  synth("explode")
  -- Hide the crate and turn it into a sensor so it stops colliding while waiting to clean up pieces.
  self.visible = false
  self:body("static", { sensor = true })
  self.timer = self.pieceLife
end

-- dt (delta time) is the seconds since the last frame.
function Crate:update(dt)
  if self.broken then
    self.timer = self.timer - dt
    if self.timer <= 0 then
      for _, piece in ipairs(self.bits) do
        if piece.alive then piece:destroy() end
      end
      self:destroy()
    end
    return
  end
  -- Break when something fast slams into it (the crate falling on its own does not count).
  for _, other in ipairs(self:touching()) do
    local velX, velY, velZ = other:vel()
    local impactSpeed = math.sqrt(velX * velX + velY * velY + velZ * velZ)
    if impactSpeed > self.breakSpeed then
      self:shatter()
      return
    end
  end
end

return Crate
