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
  -- dt is the seconds since the last frame
  self.spawnTimer = self.spawnTimer + dt * self.rate
  while self.spawnTimer >= 1 do
    self.spawnTimer = self.spawnTimer - 1
    if #self.leaves < self.maxLeaves then
      local posX, posY, posZ = self:worldPos()
      local halfSpread = self.spreadSize / 2
      table.insert(self.leaves, {
        obj = spawn("cube", { x = posX + rnd(self.spreadSize) - halfSpread, y = posY, z = posZ + rnd(self.spreadSize) - halfSpread,
                              sx = 0.25, sy = 0.03, sz = 0.18, color = rnd(leafColors), ry = rnd(360) }),
        swing = rnd(6.28),
        rest = 0,
      })
    end
  end

  -- Walk backwards so removing finished leaves does not skip items
  for index = #self.leaves, 1, -1 do
    local leaf = self.leaves[index]
    local leafObj = leaf.obj
    if not leafObj.alive then
      table.remove(self.leaves, index)
    elseif leafObj.y > self.groundY + 0.02 then
      leaf.swing = leaf.swing + dt * 2
      -- cos/sin swing between -1 and 1 to sway and tilt the leaf smoothly
      local swaySpeed = math.cos(leaf.swing) * self.sway
      leafObj:move(swaySpeed * dt, -self.fallSpeed * dt, swaySpeed * 0.5 * dt)
      leafObj.rz = math.sin(leaf.swing) * 35
      leafObj.ry = leafObj.ry + 40 * dt
    else
      leaf.rest = leaf.rest + dt
      leafObj.rz = 0
      if leaf.rest >= self.restTime then
        leafObj:destroy()
        table.remove(self.leaves, index)
      end
    end
  end
end

return FallingLeaves
