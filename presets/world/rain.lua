-- @name Rain
-- @category Effects
-- @about Rain falling over an area around the object (or around the player).
-- @needs nothing
--
-- How to use: attach to an empty object placed high up, or set followTarget
-- so the rain always falls around the player. Drops are capped and recycled.

local Rain = {}

-- settings (change these)
Rain.areaSize = 16           -- width of the square the rain covers
Rain.dropHeight = 12         -- how high above the ground the drops start
Rain.dropSpeed = 22
Rain.maxDrops = 60           -- never more than this many drops at once
Rain.rate = 60               -- new drops per second
Rain.groundY = 0             -- drops vanish below this height
Rain.followTarget = ""       -- e.g. "player" to keep the rain around them
Rain.dropColor = 0xa0c0ff
Rain.darkenSky = true        -- make the sky grey when it starts

function Rain:init()
  self.drops = {}
  self.spawnTimer = 0
  if self.darkenSky then
    sky(0x5a6470, 0x9aa4ae)
    ambient(0x8090a0, 0.45)
  end
end

function Rain:update(dt)
  local centerX, _, centerZ = self:worldPos()
  if self.followTarget ~= "" then
    local targetObj = find(self.followTarget)
    if targetObj then centerX, _, centerZ = targetObj:worldPos() end
  end

  -- dt is the seconds since the last frame
  self.spawnTimer = self.spawnTimer + dt * self.rate
  while self.spawnTimer >= 1 do
    self.spawnTimer = self.spawnTimer - 1
    if #self.drops < self.maxDrops then
      local halfArea = self.areaSize / 2
      table.insert(self.drops, spawn("cube", {
        x = centerX + rnd(self.areaSize) - halfArea, y = self.groundY + self.dropHeight * (0.6 + rnd(0.4)), z = centerZ + rnd(self.areaSize) - halfArea,
        sx = 0.04, sy = 0.5, sz = 0.04, color = self.dropColor, unlit = true, alpha = 0.7,
      }))
    end
  end

  local fallStep = self.dropSpeed * dt
  -- Walk backwards so removing finished drops does not skip items
  for index = #self.drops, 1, -1 do
    local drop = self.drops[index]
    if not drop.alive then
      table.remove(self.drops, index)
    elseif drop.y < self.groundY then
      drop:destroy()
      table.remove(self.drops, index)
    else
      drop.y = drop.y - fallStep
    end
  end
end

return Rain
