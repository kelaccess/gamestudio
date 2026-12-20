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

function Flee:update(dt)
  local p = findPlayer()
  if not p or self:dist(p) > self.scareRange then return end

  local px, _, pz = p:worldPos()
  local dx, dz = self.x - px, self.z - pz
  local d = math.sqrt(dx * dx + dz * dz)
  if d < 0.01 then dx, dz, d = 1, 0, 1 end
  local nx = self.x + dx / d * self.speed * dt
  local nz = self.z + dz / d * self.speed * dt

  -- keep inside the home circle (it slides along the edge when cornered)
  local hx, hz = nx - self.homeX, nz - self.homeZ
  local hd = math.sqrt(hx * hx + hz * hz)
  if hd > self.homeRadius then
    nx = self.homeX + hx / hd * self.homeRadius
    nz = self.homeZ + hz / hd * self.homeRadius
  end

  self:lookAt(nx + dx, self.y, nz + dz)
  self.x, self.z = nx, nz
end

function Flee:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    synth("coin")
    self:destroy()
  end
end

return Flee
