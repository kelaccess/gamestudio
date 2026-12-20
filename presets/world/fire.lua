-- @name Fire
-- @category Effects
-- @about A crackling fire: glowing embers that rise and shrink, plus a flickering light.
-- @needs nothing
--
-- How to use: attach to a log pile, brazier or an empty object on the ground.
-- The number of flames is capped and old ones are removed.

local Fire = {}

-- settings (change these)
Fire.rate = 25              -- flames per second
Fire.maxFlames = 30         -- never more than this many at once
Fire.lifetime = 0.8         -- seconds each flame lives
Fire.size = 0.35
Fire.width = 0.6            -- how wide the fire is
Fire.riseSpeed = 2.5
Fire.giveLight = true       -- light up the surroundings
Fire.crackle = true         -- quiet crackling sounds when the player is near

local flameColors = { 0xfff0a0, 0xffc040, 0xff8020, 0xff4010 }

function Fire:init()
  self.flames = {}
  self.spawnTimer = 0
  self.crackleTimer = 0
end

function Fire:update(dt)
  local posX, posY, posZ = self:worldPos()
  -- dt is the seconds since the last frame
  self.spawnTimer = self.spawnTimer + dt * self.rate
  while self.spawnTimer >= 1 do
    self.spawnTimer = self.spawnTimer - 1
    if #self.flames < self.maxFlames then
      table.insert(self.flames, {
        obj = spawn("cube", { x = posX + rnd(self.width) - self.width / 2, y = posY, z = posZ + rnd(self.width) - self.width / 2,
                              scale = self.size, color = flameColors[1], unlit = true, emissive = 1, ry = rnd(90) }),
        age = 0,
        life = self.lifetime * (0.6 + rnd(0.6)),
      })
    end
  end

  -- Walk backwards so removing expired flames does not skip items
  for index = #self.flames, 1, -1 do
    local flame = self.flames[index]
    flame.age = flame.age + dt
    local progress = flame.age / flame.life
    if not flame.obj.alive or progress >= 1 then
      if flame.obj.alive then flame.obj:destroy() end
      table.remove(self.flames, index)
    else
      -- Pull flames toward the center as they rise, like a real flame tip
      local flameX, _, flameZ = flame.obj:pos()
      flame.obj:move((posX - flameX) * 2 * dt, self.riseSpeed * dt, (posZ - flameZ) * 2 * dt)
      flame.obj.scale = self.size * (1 - progress)
      flame.obj.color = flameColors[math.min(#flameColors, 1 + flr(progress * #flameColors))]
    end
  end

  if self.giveLight then
    -- time() returns total seconds since the game started; math.sin creates a smooth flicker wave
    self:light(0xff8a30, 10, 1.3 + math.sin(time() * 13) * 0.2 + rnd(0.3))
  end
  if self.crackle then
    self.crackleTimer = self.crackleTimer - dt
    local listener = find("player")
    if self.crackleTimer <= 0 and listener and self:dist(listener) < 12 then
      self.crackleTimer = 0.3 + rnd(1.2)
      synth({ wave = "noise", freq = 3000 + rnd(2000), dur = 0.03, vol = 0.06 })
    end
  end
end

return Fire
