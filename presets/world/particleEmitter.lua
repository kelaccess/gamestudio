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
  local posX, posY, posZ = self:worldPos()
  table.insert(self.particles, {
    obj = spawn("cube", { x = posX, y = posY, z = posZ, scale = self.size, color = self.particleColor, unlit = true }),
    velX = (rnd(2) - 1) * self.spread,
    velY = self.upSpeed * (0.7 + rnd(0.6)),
    velZ = (rnd(2) - 1) * self.spread,
    age = 0,
  })
end

function ParticleEmitter:update(dt)
  -- dt is the seconds since the last frame
  if self.emitting then
    self.spawnTimer = self.spawnTimer + dt * self.rate
    while self.spawnTimer >= 1 do
      self.spawnTimer = self.spawnTimer - 1
      if #self.particles < self.maxParticles then self:emit() end
    end
  end

  -- Walk backwards so removing finished particles does not skip items
  for index = #self.particles, 1, -1 do
    local particle = self.particles[index]
    particle.age = particle.age + dt
    if not particle.obj.alive or particle.age >= self.lifetime then
      if particle.obj.alive then particle.obj:destroy() end
      table.remove(self.particles, index)
    else
      particle.velY = particle.velY - self.fall * dt
      particle.obj:move(particle.velX * dt, particle.velY * dt, particle.velZ * dt)
      particle.obj.scale = self.size * (1 - particle.age / self.lifetime)
      particle.obj.ry = particle.obj.ry + 360 * dt
    end
  end
end

return ParticleEmitter
