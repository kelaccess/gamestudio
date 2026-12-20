-- @name Smoke puffs
-- @category Effects
-- @about Soft grey puffs that rise, grow and fade away, like a chimney or a campfire.
-- @needs nothing
--
-- How to use: attach to a chimney top, exhaust pipe or campfire.
-- The number of puffs is capped and old ones are removed.

local SmokePuffs = {}

-- settings (change these)
SmokePuffs.rate = 4            -- puffs per second
SmokePuffs.maxPuffs = 16       -- never more than this many at once
SmokePuffs.lifetime = 3        -- seconds each puff lives
SmokePuffs.startSize = 0.3
SmokePuffs.endSize = 1.4
SmokePuffs.riseSpeed = 1.5
SmokePuffs.windX = 0.4         -- drift sideways (x, z)
SmokePuffs.windZ = 0
SmokePuffs.smokeColor = 0x9a9a9a

function SmokePuffs:init()
  self.puffs = {}
  self.spawnTimer = 0
end

function SmokePuffs:update(dt)
  self.spawnTimer = self.spawnTimer + dt * self.rate
  while self.spawnTimer >= 1 do
    self.spawnTimer = self.spawnTimer - 1
    if #self.puffs < self.maxPuffs then
      local x, y, z = self:worldPos()
      table.insert(self.puffs, {
        obj = spawn("sphere", { x = x + rnd(0.3) - 0.15, y = y, z = z + rnd(0.3) - 0.15,
                                scale = self.startSize, color = self.smokeColor, alpha = 0.7 }),
        age = 0,
        drift = rnd(6.28),
      })
    end
  end

  for i = #self.puffs, 1, -1 do
    local p = self.puffs[i]
    p.age = p.age + dt
    local t = p.age / self.lifetime
    if not p.obj.alive or t >= 1 then
      if p.obj.alive then p.obj:destroy() end
      table.remove(self.puffs, i)
    else
      local wobble = math.sin(p.age * 2 + p.drift) * 0.3
      p.obj:move((self.windX + wobble) * dt, self.riseSpeed * (1 - t * 0.5) * dt, self.windZ * dt)
      p.obj.scale = lerp(self.startSize, self.endSize, t)
      p.obj.alpha = 0.7 * (1 - t)
    end
  end
end

return SmokePuffs
