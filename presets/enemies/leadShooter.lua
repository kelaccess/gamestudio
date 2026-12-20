-- @name Lead Shooter
-- @category Enemies
-- @about A sharpshooter that aims where the player is going to be, not where they are.
-- @needs nothing (bullets are made by the script)
--
-- How to use: attach to a gun or guard. Running in a straight line is no longer
-- safe; change direction to dodge. Change the settings below.

local Shooter = {}

-- settings (change these)
Shooter.range = 18
Shooter.fireRate = 0.8     -- shots per second
Shooter.lead = 1           -- 0 = aim at the player, 1 = aim fully ahead of them
Shooter.bulletSpeed = 14
Shooter.bulletLife = 2
Shooter.maxBullets = 8
Shooter.bulletColor = 0xffaa20
Shooter.power = 1
Shooter.health = 3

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

function Shooter:init()
  self.bullets = {}
  self.reload = 1
  self.vx, self.vy, self.vz = 0, 0, 0     -- the player's measured velocity
end

function Shooter:update(dt)
  moveBullets(self, dt)
  self.reload = self.reload - dt
  local p = findPlayer()
  if not p or dt <= 0 then return end

  -- measure how fast the player moves (works with or without a physics body)
  local px, py, pz = p:worldPos()
  if self.lastX then
    local k = math.min(1, dt * 8)
    self.vx = lerp(self.vx, (px - self.lastX) / dt, k)
    self.vy = lerp(self.vy, (py - self.lastY) / dt, k)
    self.vz = lerp(self.vz, (pz - self.lastZ) / dt, k)
  end
  self.lastX, self.lastY, self.lastZ = px, py, pz
  if self:dist(p) > self.range then return end

  -- guess the flight time, then where the player will be by then (twice, to refine it)
  local x, y, z = self:worldPos()
  local ax, ay, az = px, py, pz
  for _ = 1, 2 do
    local t = math.sqrt((ax - x) ^ 2 + (ay - y) ^ 2 + (az - z) ^ 2) / self.bulletSpeed * self.lead
    ax, ay, az = px + self.vx * t, py + math.max(self.vy, 0) * t, pz + self.vz * t
  end
  self:lookAt(ax, y, az)

  if self.reload <= 0 and #self.bullets < self.maxBullets then
    self.reload = 1 / self.fireRate
    local fx, _, fz = self:forward()
    local mx, my, mz = x + fx, y, z + fz
    local dx, dy, dz = ax - mx, ay - my, az - mz
    local len = math.max(math.sqrt(dx * dx + dy * dy + dz * dz), 0.01)
    local b = spawn("sphere", { x = mx, y = my, z = mz, scale = 0.2, color = self.bulletColor, unlit = true })
    table.insert(self.bullets, { obj = b, dx = dx / len, dy = dy / len, dz = dz / len, life = self.bulletLife })
    synth("laser", { freq = 900 })
  end
end

function Shooter:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    for _, b in ipairs(self.bullets) do b.obj:destroy() end
    synth("explode")
    self:destroy()
  end
end

return Shooter
