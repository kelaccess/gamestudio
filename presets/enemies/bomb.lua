-- @name Bomb
-- @category Combat
-- @about Blinks faster and faster, then explodes: hurts and pushes everything nearby.
-- @needs nothing (give it a dynamic body if you want to throw it)
--
-- How to use: attach to a sphere. With lit = false it waits until another
-- script sets `bomb.lit = true`. Change the settings below.

local Bomb = {}

-- settings (change these)
Bomb.fuse = 3            -- seconds until it goes off
Bomb.lit = true          -- false = waits until something sets bomb.lit = true
Bomb.radius = 4          -- blast reach in metres
Bomb.force = 12          -- push given to bodies in the blast
Bomb.power = 2           -- damage at the centre of the blast (at least 1 at the edge)
Bomb.flashColor = 0xffcc33

local function findPlayer()
  return find("player") or findAll("player")[1]
end

local function hurt(target, amount, from)
  if not target or not target.alive then return end
  if target.damage then
    target:damage(amount, from)
  elseif target == findPlayer() then
    target.health = (target.health or 3) - amount
  end
end

local function explode(self)
  local x, y, z = self:worldPos()
  synth("explode")
  for _, o in ipairs(findAll()) do
    if o ~= self and o.alive then
      local d = o:dist(x, y, z)
      if d < self.radius then
        local ox, oy, oz = o:worldPos()
        local closeness = 1 - d / self.radius
        local k = self.force * closeness / math.max(d, 0.1)
        o:impulse((ox - x) * k, (oy - y) * k + self.force * closeness * 0.5, (oz - z) * k)
        hurt(o, math.max(1, flr(self.power * closeness + 0.5)), self)
      end
    end
  end
  -- a quick glowing ball shows the blast
  self.blast = spawn("sphere", { x = x, y = y, z = z, scale = 0.5, color = self.flashColor, unlit = true, alpha = 0.7 })
  self.blastTime = 0
  self.visible = false
end

function Bomb:init()
  self.timer = self.fuse
  self.baseEmissive = self.emissive
end

function Bomb:update(dt)
  if self.blast then
    self.blastTime = self.blastTime + dt
    self.blast.scale = 0.5 + self.blastTime / 0.3 * self.radius * 2
    self.blast.alpha = 0.7 * (1 - self.blastTime / 0.3)
    if self.blastTime >= 0.3 then
      self.blast:destroy()
      self:destroy()
    end
    return
  end
  if not self.lit then return end

  self.timer = self.timer - dt
  -- blink: slow at first, quick near the end
  local rate = 2 + 12 * (1 - math.max(self.timer, 0) / self.fuse)
  self.emissive = (math.sin(time() * rate * 6.28) > 0) and 1 or self.baseEmissive
  if self.timer <= 0 then explode(self) end
end

return Bomb
