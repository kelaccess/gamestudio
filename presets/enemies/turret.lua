-- @name Turret
-- @category Enemies
-- @about Slowly turns to face the player and fires bullets when it has them lined up.
-- @needs nothing (best as a static object; bullets are made by the script)
--
-- How to use: attach to a cube or cylinder. The turret's front is its -Z side.
-- Bullets fly straight, hurt what they hit and disappear. Change the settings below.

local Turret = {}

-- settings (change these)
Turret.range = 15          -- only shoots at players inside this distance
Turret.turnSpeed = 90      -- degrees per second
Turret.aimAngle = 10       -- fires when it faces the player within this many degrees
Turret.fireRate = 1        -- shots per second
Turret.bulletSpeed = 12
Turret.bulletLife = 2      -- seconds before a bullet fizzles out
Turret.maxBullets = 10     -- never more bullets than this at once
Turret.bulletColor = 0xff4040
Turret.power = 1           -- damage per bullet
Turret.health = 5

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

local function moveBullets(self, dt)
  for i = #self.bullets, 1, -1 do
    local b = self.bullets[i]
    local step = self.bulletSpeed * dt
    local x, y, z = b.obj:pos()
    local hit = raycast(x, y, z, b.dx, b.dy, b.dz, step)
    if hit == self then hit = nil end
    b.life = b.life - dt
    if hit or b.life <= 0 or not b.obj.alive then
      hurt(hit, self.power, self)
      b.obj:destroy()
      table.remove(self.bullets, i)
    else
      b.obj:setPos(x + b.dx * step, y + b.dy * step, z + b.dz * step)
    end
  end
end

function Turret:init()
  self.bullets = {}
  self.reload = 0
end

function Turret:update(dt)
  self.reload = math.max(0, self.reload - dt)
  local p = findPlayer()
  if p and self:dist(p) < self.range then
    local x, y, z = self:worldPos()
    local px, py, pz = p:worldPos()
    local want = math.deg(math.atan(x - px, z - pz))  -- the angle that faces the player
    local diff = (want - self.ry + 180) % 360 - 180
    self.ry = self.ry + clamp(diff, -self.turnSpeed * dt, self.turnSpeed * dt)

    if math.abs(diff) < self.aimAngle and self.reload <= 0 and #self.bullets < self.maxBullets then
      self.reload = 1 / self.fireRate
      local fx, _, fz = self:forward()
      local mx, my, mz = x + fx, y, z + fz          -- muzzle just in front of the turret
      local dx, dy, dz = px - mx, py - my, pz - mz
      local len = math.max(math.sqrt(dx * dx + dy * dy + dz * dz), 0.01)
      local b = spawn("sphere", { x = mx, y = my, z = mz, scale = 0.25, color = self.bulletColor, unlit = true })
      table.insert(self.bullets, { obj = b, dx = dx / len, dy = dy / len, dz = dz / len, life = self.bulletLife })
      synth("laser")
    end
  end
  moveBullets(self, dt)
end

function Turret:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    for _, b in ipairs(self.bullets) do b.obj:destroy() end
    synth("explode")
    self:destroy()
  end
end

return Turret
