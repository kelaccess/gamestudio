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
  -- dt is the seconds since the last frame
  self.spawnTimer = self.spawnTimer + dt * self.rate
  while self.spawnTimer >= 1 do
    self.spawnTimer = self.spawnTimer - 1
    if #self.puffs < self.maxPuffs then
      local posX, posY, posZ = self:worldPos()
      table.insert(self.puffs, {
        obj = spawn("sphere", { x = posX + rnd(0.3) - 0.15, y = posY, z = posZ + rnd(0.3) - 0.15,
                                scale = self.startSize, color = self.smokeColor, alpha = 0.7 }),
        age = 0,
        drift = rnd(6.28),
      })
    end
  end

  -- Walk backwards so removing faded puffs does not skip items
  for index = #self.puffs, 1, -1 do
    local puff = self.puffs[index]
    puff.age = puff.age + dt
    local progress = puff.age / self.lifetime
    if not puff.obj.alive or progress >= 1 then
      if puff.obj.alive then puff.obj:destroy() end
      table.remove(self.puffs, index)
    else
      -- math.sin adds a gentle side-to-side sway between -0.3 and 0.3
      local wobble = math.sin(puff.age * 2 + puff.drift) * 0.3
      puff.obj:move((self.windX + wobble) * dt, self.riseSpeed * (1 - progress * 0.5) * dt, self.windZ * dt)
      -- lerp grows the puff smoothly from startSize to endSize as it ages
      puff.obj.scale = lerp(self.startSize, self.endSize, progress)
      puff.obj.alpha = 0.7 * (1 - progress)
    end
  end
end

return SmokePuffs
