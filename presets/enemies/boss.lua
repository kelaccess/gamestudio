-- @name Boss
-- @category Enemies
-- @about A boss with three phases: it circles and shoots, then sprays bullets, then chases you.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to a big object in an arena. It circles the spot it starts
-- next to and shows a health bar at the top of the screen while you are near.
-- Hurt it with anything that calls boss:damage(n). Change the settings below.

local Boss = {}

-- settings (change these)
Boss.title = "THE BIG CUBE"
Boss.health = 30
Boss.phase2At = 0.66     -- phase 2 starts below this much health (0-1)
Boss.phase3At = 0.33     -- phase 3 starts below this much health
Boss.circleRadius = 6
Boss.chaseSpeed = 3      -- phase 3 walking speed
Boss.bulletSpeed = 10
Boss.maxBullets = 40
Boss.bulletColor = 0xff66cc
Boss.power = 1
Boss.barRange = 30       -- shows the health bar while the player is this close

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

-- Fires one bullet along the ground, turned `angle` degrees from the player direction.
local function fire(self, px, pz, angle)
  if #self.bullets >= self.maxBullets then return end
  local x, y, z = self:worldPos()
  local a = math.atan(pz - z, px - x) + math.rad(angle)
  local dx, dz = math.cos(a), math.sin(a)
  local b = spawn("sphere", { x = x + dx * 1.5, y = y, z = z + dz * 1.5, scale = 0.35, color = self.bulletColor, unlit = true })
  table.insert(self.bullets, { obj = b, dx = dx, dz = dz, life = 3 })
end

local function moveBullets(self, dt)
  for i = #self.bullets, 1, -1 do
    local b = self.bullets[i]
    local step = self.bulletSpeed * dt
    local x, y, z = b.obj:pos()
    local hit = raycast(x, y, z, b.dx, 0, b.dz, step)
    if hit == self then hit = nil end
    b.life = b.life - dt
    if hit or b.life <= 0 or not b.obj.alive then
      hurt(hit, self.power, self)
      b.obj:destroy()
      table.remove(self.bullets, i)
    else
      b.obj:setPos(x + b.dx * step, y, z + b.dz * step)
    end
  end
end

function Boss:init()
  self.maxHealth = self.health
  self.homeX, self.homeZ = self.x - self.circleRadius, self.z
  self.angle, self.phase, self.reload, self.pause = 0, 1, 2, 0
  self.bullets = {}
  self.baseColor = self.color
end

function Boss:update(dt)
  moveBullets(self, dt)
  self.reload = self.reload - dt
  if self.pause > 0 then                      -- roaring between phases
    self.pause = self.pause - dt
    self.color = (time() % 0.2 < 0.1) and 0xffffff or self.baseColor
    if self.pause <= 0 then self.color = self.phase == 3 and 0xff3030 or self.baseColor end
    return
  end

  local p = findPlayer()
  local px, pz = self.homeX, self.homeZ
  if p then
    local py
    px, py, pz = p:worldPos()
  end

  if self.phase < 3 then
    self.angle = self.angle + dt * (self.phase == 1 and 0.5 or 0.9)
    self.x = self.homeX + math.cos(self.angle) * self.circleRadius
    self.z = self.homeZ + math.sin(self.angle) * self.circleRadius
  elseif p and self:dist(p) > 2.5 then
    local dx, dz = px - self.x, pz - self.z
    local d = math.max(math.sqrt(dx * dx + dz * dz), 0.01)
    self:move(dx / d * self.chaseSpeed * dt, 0, dz / d * self.chaseSpeed * dt)
  end
  self:lookAt(px, self.y, pz)

  if p and self.reload <= 0 then
    if self.phase == 1 then
      fire(self, px, pz, 0)
      self.reload = 1.2
    elseif self.phase == 2 then
      for a = -30, 30, 15 do fire(self, px, pz, a) end
      self.reload = 1.4
    else
      for a = 0, 315, 45 do fire(self, px, pz, a) end
      self.reload = 2
    end
    synth("laser")
  end
end

function Boss:damage(amount, from)
  if self.pause > 0 then return end           -- can't be hurt while roaring
  self.health = self.health - amount
  local frac = self.health / self.maxHealth
  local newPhase = frac < self.phase3At and 3 or frac < self.phase2At and 2 or 1
  if self.health <= 0 then
    for _, b in ipairs(self.bullets) do b.obj:destroy() end
    synth("explode")
    self:destroy()
  elseif newPhase > self.phase then
    self.phase, self.pause = newPhase, 1
    synth("powerup")
  end
end

function Boss:draw()
  local p = findPlayer()
  if not p or self:dist(p) > self.barRange then return end
  local w = screen()
  text(self.title, w / 2, 4, 7, nil, "center")
  bar(w * 0.2, 14, w * 0.6, 5, self.health / self.maxHealth, 8, 1)
end

return Boss
