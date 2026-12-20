-- @name Particle emitter
-- @category Effects
-- @about Sprays small short-lived cubes like a fountain of sparks.
-- @needs nothing
--
-- How to use: attach to any object; particles shoot out of its centre.
-- Old particles are removed automatically, so it never piles up.

local ParticleEmitter = {}

-- settings (change these)
ParticleEmitter.rate = 20             -- particles per second
ParticleEmitter.maxParticles = 40     -- never more than this many at once
ParticleEmitter.lifetime = 1.2        -- seconds each particle lives
ParticleEmitter.size = 0.15
ParticleEmitter.upSpeed = 6           -- how hard they shoot up
ParticleEmitter.spread = 2.5          -- how far sideways they fly
ParticleEmitter.fall = 12             -- gravity on the particles (0 = float)
ParticleEmitter.particleColor = 0xffd040
ParticleEmitter.emitting = true       -- set to false to pause

function ParticleEmitter:init()
  self.particles = {}
  self.spawnTimer = 0
end

function ParticleEmitter:emit()
  local x, y, z = self:worldPos()
  table.insert(self.particles, {
    obj = spawn("cube", { x = x, y = y, z = z, scale = self.size, color = self.particleColor, unlit = true }),
    vx = (rnd(2) - 1) * self.spread,
    vy = self.upSpeed * (0.7 + rnd(0.6)),
    vz = (rnd(2) - 1) * self.spread,
    age = 0,
  })
end

function ParticleEmitter:update(dt)
  if self.emitting then
    self.spawnTimer = self.spawnTimer + dt * self.rate
    while self.spawnTimer >= 1 do
      self.spawnTimer = self.spawnTimer - 1
      if #self.particles < self.maxParticles then self:emit() end
    end
  end

  for i = #self.particles, 1, -1 do
    local p = self.particles[i]
    p.age = p.age + dt
    if not p.obj.alive or p.age >= self.lifetime then
      if p.obj.alive then p.obj:destroy() end
      table.remove(self.particles, i)
    else
      p.vy = p.vy - self.fall * dt
      p.obj:move(p.vx * dt, p.vy * dt, p.vz * dt)
      p.obj.scale = self.size * (1 - p.age / self.lifetime)
      p.obj.ry = p.obj.ry + 360 * dt
    end
  end
end

return ParticleEmitter
