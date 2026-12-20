-- @name Flee
-- @category Enemies
-- @about Runs away from the player when they get close, but never strays too far from home.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to a timid critter. Good for things the player has to
-- corner or catch. Change the settings below.

local Flee = {}

-- settings (change these)
Flee.scareRange = 6      -- starts running inside this distance
Flee.speed = 4           -- metres per second
Flee.homeRadius = 10     -- stays within this distance of where it started
Flee.health = 1

local function findPlayer()
  return find("player") or findAll("player")[1]
end

function Flee:init()
  self.homeX, self.homeZ = self.x, self.z
end

-- dt is the seconds passed since the last frame
function Flee:update(dt)
  local player = findPlayer()
  -- dist() measures straight-line distance in metres to another object
  if not player or self:dist(player) > self.scareRange then return end

  local playerX, _, playerZ = player:worldPos()
  local dirX, dirZ = self.x - playerX, self.z - playerZ
  local distance = math.sqrt(dirX * dirX + dirZ * dirZ)
  if distance < 0.01 then dirX, dirZ, distance = 1, 0, 1 end
  local nextX = self.x + dirX / distance * self.speed * dt
  local nextZ = self.z + dirZ / distance * self.speed * dt

  -- keep inside the home circle (it slides along the edge when cornered)
  local fromHomeX, fromHomeZ = nextX - self.homeX, nextZ - self.homeZ
  local homeDistance = math.sqrt(fromHomeX * fromHomeX + fromHomeZ * fromHomeZ)
  if homeDistance > self.homeRadius then
    nextX = self.homeX + fromHomeX / homeDistance * self.homeRadius
    nextZ = self.homeZ + fromHomeZ / homeDistance * self.homeRadius
  end

  -- lookAt() rotates this object to face the way it is running
  self:lookAt(nextX + dirX, self.y, nextZ + dirZ)
  self.x, self.z = nextX, nextZ
end

-- damage() is the standard function other scripts call to hurt this enemy
function Flee:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    synth("coin")
    self:destroy()
  end
end

return Flee
