-- @name Falling leaves
-- @category Effects
-- @about Leaves that drift down from a tree, swaying and tumbling as they fall.
-- @needs nothing
--
-- How to use: attach to a tree top (or an empty object above it). The number
-- of leaves is capped and old ones are removed after landing.

local FallingLeaves = {}

-- settings (change these)
FallingLeaves.rate = 2            -- new leaves per second
FallingLeaves.maxLeaves = 20      -- never more than this many at once
FallingLeaves.spreadSize = 4      -- width of the area they fall from
FallingLeaves.fallSpeed = 0.8
FallingLeaves.sway = 1            -- how far they swing side to side
FallingLeaves.groundY = 0         -- leaves stop here
FallingLeaves.restTime = 2        -- seconds they lie on the ground before vanishing

local leafColors = { 0xd9822b, 0xc9472a, 0xe8b33a, 0x8fa33a }

function FallingLeaves:init()
  self.leaves = {}
  self.spawnTimer = 0
end

function FallingLeaves:update(dt)
  self.spawnTimer = self.spawnTimer + dt * self.rate
  while self.spawnTimer >= 1 do
    self.spawnTimer = self.spawnTimer - 1
    if #self.leaves < self.maxLeaves then
      local x, y, z = self:worldPos()
      local half = self.spreadSize / 2
      table.insert(self.leaves, {
        obj = spawn("cube", { x = x + rnd(self.spreadSize) - half, y = y, z = z + rnd(self.spreadSize) - half,
                              sx = 0.25, sy = 0.03, sz = 0.18, color = rnd(leafColors), ry = rnd(360) }),
        swing = rnd(6.28),
        rest = 0,
      })
    end
  end

  for i = #self.leaves, 1, -1 do
    local l = self.leaves[i]
    local o = l.obj
    if not o.alive then
      table.remove(self.leaves, i)
    elseif o.y > self.groundY + 0.02 then
      l.swing = l.swing + dt * 2
      local side = math.cos(l.swing) * self.sway
      o:move(side * dt, -self.fallSpeed * dt, side * 0.5 * dt)
      o.rz = math.sin(l.swing) * 35
      o.ry = o.ry + 40 * dt
    else
      l.rest = l.rest + dt
      o.rz = 0
      if l.rest >= self.restTime then
        o:destroy()
        table.remove(self.leaves, i)
      end
    end
  end
end

return FallingLeaves
