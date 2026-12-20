-- @name Grid mover
-- @category Movement
-- @about Steps exactly one tile at a time with WASD/arrows, sliding smoothly, and stops at walls.
-- @needs nothing (no body, or a kinematic body)
--
-- How to use: attach to your player for puzzle or dungeon games. Hold a
-- direction to keep walking. Anything solid in the way blocks the step.

local GridMover = {}

-- settings (change these)
GridMover.tileSize = 1      -- size of one grid square
GridMover.stepTime = 0.15   -- seconds to slide one tile
GridMover.turnToFace = true -- rotate to face the walking direction

function GridMover:init()
  -- snap to the grid at the start
  self.x = flr(self.x / self.tileSize + 0.5) * self.tileSize
  self.z = flr(self.z / self.tileSize + 0.5) * self.tileSize
  self.fromX, self.fromZ = self.x, self.z
  self.toX, self.toZ = self.x, self.z
  self.stepT = 1
end

-- dt is the number of seconds since the last frame
function GridMover:update(dt)
  if self.stepT < 1 then
    self.stepT = math.min(1, self.stepT + dt / self.stepTime)
    -- lerp() blends smoothly from the starting tile to the target tile
    self.x = lerp(self.fromX, self.toX, self.stepT)
    self.z = lerp(self.fromZ, self.toZ, self.stepT)
    return
  end

  -- pick one direction (no diagonals); btn() is true while the key is held
  local stepX, stepZ = 0, 0
  if btn("left") then stepX = -1 elseif btn("right") then stepX = 1
  elseif btn("up") then stepZ = -1 elseif btn("down") then stepZ = 1 end
  if stepX == 0 and stepZ == 0 then return end

  if self.turnToFace then self.ry = math.deg(math.atan(-stepX, -stepZ)) end

  -- look one tile ahead for walls (start the ray just outside our own body)
  local posX, posY, posZ = self:worldPos()
  local edge = math.max(self.sx, self.sz) / 2 + 0.02
  -- raycast() shoots an invisible line to check for solid objects ahead
  local hit = raycast(posX + stepX * edge, posY, posZ + stepZ * edge, stepX, 0, stepZ, self.tileSize * 0.9)
  if hit then return end

  self.fromX, self.fromZ = self.x, self.z
  self.toX, self.toZ = self.x + stepX * self.tileSize, self.z + stepZ * self.tileSize
  self.stepT = 0
  synth("step")
end

return GridMover
