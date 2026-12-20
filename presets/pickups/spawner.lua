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
  local x, y, z = self:worldPos()
  x = x + rnd(self.spread * 2) - self.spread
  z = z + rnd(self.spread * 2) - self.spread
  local template = self.templateName ~= "" and find(self.templateName) or nil
  local o
  if template then
    -- move the template to the spot, copy it, and put it back
    -- (the copy's script init runs right away, so it sees the right position)
    local tx, ty, tz = template:pos()
    template:setPos(x, y, z)
    o = template:clone()
    template:setPos(tx, ty, tz)
    o.visible = true
  else
    o = spawn("sphere", { x = x, y = y, z = z, scale = 0.6, color = rnd(15) // 1 + 1, body = "dynamic" })
  end
  table.insert(self.made, o)
end

function Spawner:update(dt)
  -- forget copies that were destroyed (collected, killed, fell in a kill zone ...)
  for i = #self.made, 1, -1 do
    if not self.made[i].alive then table.remove(self.made, i) end
  end
  self.timer = (self.timer or self.every) - dt
  if self.timer <= 0 then
    self.timer = self.every
    if #self.made < self.maxAlive then self:makeOne() end
  end
end

return Spawner
