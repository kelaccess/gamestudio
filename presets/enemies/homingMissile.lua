-- @name Homing Missile
-- @category Combat
-- @about Flies forward and steers toward its target, blowing up on contact.
-- @needs no body (it checks for hits with raycasts)
--
-- How to use: spawn it facing roughly the right way with
--   local m = spawn("cone", { x = x, y = y, z = z, ry = self.ry, scale = 0.3, script = "scripts/homingMissile.lua" })
--   m.owner = self      -- it never hits the one who fired it
--   m.target = enemy    -- optional; the default target is the player
-- Change the settings below.

local Missile = {}

-- settings (change these)
Missile.speed = 8           -- metres per second
Missile.turnRate = 2.5      -- how sharply it steers (higher = tighter turns)
Missile.lifetime = 6        -- seconds before it blows up on its own
Missile.power = 2           -- damage to whatever is caught in the blast
Missile.blastRadius = 2
Missile.blastForce = 8      -- push given to bodies in the blast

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
    if o ~= self and o ~= self.owner and o.alive then
      local d = o:dist(x, y, z)
      if d < self.blastRadius then
        local ox, oy, oz = o:worldPos()
        local k = self.blastForce * (1 - d / self.blastRadius) / math.max(d, 0.1)
        o:impulse((ox - x) * k, (oy - y) * k + self.blastForce * 0.5, (oz - z) * k)
        hurt(o, self.power, self)
      end
    end
  end
  self:destroy()
end

function Missile:init()
  self.age = 0
  self.emissive = 0.5
end

function Missile:update(dt)
  self.age = self.age + dt
  if self.age > self.lifetime then return explode(self) end

  local x, y, z = self:worldPos()
  local fx, fy, fz = self:forward()
  local t = self.target
  if not (t and t.alive) then t = findPlayer() end
  if t then
    local tx, ty, tz = t:worldPos()
    local dx, dy, dz = tx - x, ty - y, tz - z
    local d = math.sqrt(dx * dx + dy * dy + dz * dz)
    if d < 0.7 then return explode(self) end
    -- bend the flight direction a little toward the target each frame
    local k = math.min(1, self.turnRate * dt)
    fx, fy, fz = fx + (dx / d - fx) * k, fy + (dy / d - fy) * k, fz + (dz / d - fz) * k
    self:lookAt(x + fx, y + fy, z + fz)
    fx, fy, fz = self:forward()
  end

  local step = self.speed * dt
  local hit = raycast(x, y, z, fx, fy, fz, step)
  if hit and hit ~= self and hit ~= self.owner then return explode(self) end
  self:move(fx * step, fy * step, fz * step)
end

return Missile
