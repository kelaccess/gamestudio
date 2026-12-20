-- @name Spawner
-- @category Game logic
-- @about Makes a new copy of a template object every few seconds (up to a maximum alive at once).
-- @needs a template object named templateName (optional: it spawns plain balls without one)
--
-- How to use: attach to an invisible or decorative object where things should appear.
-- The template is copied with its body and script (o:clone()), so you can spawn
-- coins, enemies, falling rocks ... Hide the template somewhere out of sight.

local Spawner = {}

-- settings (change these)
Spawner.templateName = ""  -- "" = spawn a simple physics ball
Spawner.every = 3          -- seconds between spawns
Spawner.maxAlive = 5       -- stop while this many copies exist
Spawner.spread = 1         -- random offset so copies don't stack exactly

function Spawner:init()
  self.made = {}
end

function Spawner:makeOne()
  local spawnX, spawnY, spawnZ = self:worldPos()
  spawnX = spawnX + rnd(self.spread * 2) - self.spread
  spawnZ = spawnZ + rnd(self.spread * 2) - self.spread
  local template = self.templateName ~= "" and find(self.templateName) or nil
  local copy
  if template then
    -- Move the template to the spawn spot, copy it, and put it back.
    -- The copy's init runs immediately, so it sees the right starting position.
    local templateX, templateY, templateZ = template:pos()
    template:setPos(spawnX, spawnY, spawnZ)
    copy = template:clone()
    template:setPos(templateX, templateY, templateZ)
    copy.visible = true
  else
    copy = spawn("sphere", { x = spawnX, y = spawnY, z = spawnZ, scale = 0.6, color = rnd(15) // 1 + 1, body = "dynamic" })
  end
  table.insert(self.made, copy)
end

-- dt (delta time) is the seconds since the last frame.
function Spawner:update(dt)
  -- Forget copies that were destroyed (collected, killed, fell in a kill zone, etc.).
  for index = #self.made, 1, -1 do
    if not self.made[index].alive then table.remove(self.made, index) end
  end
  self.timer = (self.timer or self.every) - dt
  if self.timer <= 0 then
    self.timer = self.every
    if #self.made < self.maxAlive then self:makeOne() end
  end
end

return Spawner
