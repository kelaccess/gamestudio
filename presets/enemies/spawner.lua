-- @name Enemy Spawner
-- @category Enemies
-- @about Keeps producing enemies around itself, never more than a set number at once.
-- @needs the enemy script file in your project (scripts/chaser.lua by default)
--
-- How to use: attach to a pad, portal or empty object. New enemies get the tag
-- "enemy" and the script named below. Change the settings below.

local Spawner = {}

-- settings (change these)
Spawner.enemyScript = "scripts/chaser.lua"   -- "" for no script
Spawner.enemyShape = "cube"                  -- a shape name or a model path
Spawner.enemyColor = 0xd04040
Spawner.enemySize = 0.8
Spawner.enemyBody = nil      -- e.g. "kinematic" or "character"; nil = no body
Spawner.every = 3            -- seconds between spawns
Spawner.maxAlive = 4         -- most enemies alive at once
Spawner.totalLimit = 0       -- stop after this many (0 = never stop)
Spawner.spawnRadius = 2      -- scatter around the spawner
Spawner.activeRange = 25     -- only spawns while the player is this close (0 = always)

local function findPlayer()
  return find("player") or findAll("player")[1]
end

function Spawner:init()
  self.timer = self.every
  self.spawned = {}
  self.count = 0
end

function Spawner:update(dt)
  for i = #self.spawned, 1, -1 do
    if not self.spawned[i].alive then table.remove(self.spawned, i) end
  end
  if self.totalLimit > 0 and self.count >= self.totalLimit then return end
  if #self.spawned >= self.maxAlive then return end
  if self.activeRange > 0 then
    local p = findPlayer()
    if not p or self:dist(p) > self.activeRange then return end
  end

  self.timer = self.timer - dt
  if self.timer > 0 then return end
  self.timer = self.every

  local x, y, z = self:worldPos()
  local a, r = rnd(math.pi * 2), rnd(self.spawnRadius)
  local e = spawn(self.enemyShape, {
    x = x + math.cos(a) * r, y = y + self.enemySize / 2, z = z + math.sin(a) * r,
    scale = self.enemySize, color = self.enemyColor, tag = "enemy",
    script = self.enemyScript ~= "" and self.enemyScript or nil,
    body = self.enemyBody,
  })
  table.insert(self.spawned, e)
  self.count = self.count + 1
  synth("powerup", { vol = 0.3 })
end

return Spawner
