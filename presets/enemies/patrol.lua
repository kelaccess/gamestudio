-- @name Patrol
-- @category Enemies
-- @about Walks back and forth between its start and a point a few metres away.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to an enemy object. It walks along the x or z axis,
-- waits a moment at each end and walks back. Bumps into the player hurt them.
-- Change the settings below.

local Patrol = {}

-- settings (change these)
Patrol.distance = 4      -- metres between the two end points
Patrol.speed = 2         -- metres per second
Patrol.waitTime = 0.5    -- pause at each end (seconds)
Patrol.axis = "x"        -- "x" or "z": which way to walk
Patrol.power = 1         -- damage when it bumps into the player
Patrol.health = 3

local function findPlayer()
  return find("player") or findAll("player")[1]
end

function Patrol:init()
  self.startX, self.startZ = self.x, self.z
  self.progress = 0      -- 0 = at the start, 1 = at the far end
  self.heading = 1
  self.waiting = 0
  self.hitCooldown = 0
end

-- dt is the seconds passed since the last frame
function Patrol:update(dt)
  self.hitCooldown = math.max(0, self.hitCooldown - dt)
  local player = findPlayer()
  -- dist() measures straight-line distance in metres to another object
  if player and self.hitCooldown <= 0 and self:dist(player) < 1.2 then
    -- damage() is the standard function used to hurt an object with health
    if player.damage then
      player:damage(self.power, self)
    else
      player.health = (player.health or 3) - self.power
    end
    self.hitCooldown = 1
  end

  if self.waiting > 0 then
    self.waiting = self.waiting - dt
    return
  end
  self.progress = self.progress + self.heading * self.speed * dt / math.max(self.distance, 0.01)
  if self.progress >= 1 or self.progress <= 0 then
    self.progress = clamp(self.progress, 0, 1)
    self.heading = -self.heading
    self.waiting = self.waitTime
  end

  local offset = self.progress * self.distance
  local nextX, nextZ = self.startX, self.startZ
  local dirX, dirZ = 0, 0
  if self.axis == "z" then
    nextZ, dirZ = nextZ + offset, self.heading
  else
    nextX, dirX = nextX + offset, self.heading
  end
  self.x, self.z = nextX, nextZ
  -- lookAt() rotates this enemy to face the direction it is walking
  self:lookAt(nextX + dirX, self.y, nextZ + dirZ)
end

-- damage() is the standard function other scripts call to hurt this enemy
function Patrol:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    synth("explode")
    self:destroy()
  end
end

return Patrol
