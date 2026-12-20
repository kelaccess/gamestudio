-- @name Bullet
-- @category Combat
-- @about Flies straight ahead, hurts the first thing it hits and removes itself.
-- @needs no body (it checks for hits with raycasts)
--
-- How to use: spawn it from a gun script, facing the way it should fly:
--   local b = spawn("sphere", { x = x, y = y, z = z, ry = self.ry, scale = 0.2, script = "scripts/bullet.lua" })
--   b.owner = self          -- so it never hits the shooter
--   b:lookAt(tx, ty, tz)    -- optional: aim at a point
-- Keep your own count of live bullets so a fast gun can't flood the scene.

local Bullet = {}

-- settings (change these)
Bullet.speed = 15        -- metres per second
Bullet.lifetime = 3      -- seconds before it disappears on its own
Bullet.power = 1         -- damage dealt
Bullet.hitRadius = 0.5   -- also hits the player and "enemy" tagged objects this close
Bullet.hitTag = "enemy"

local function findPlayer()
  return find("player") or findAll("player")[1]
end

local function hurt(target, amount, from)
  if not target or not target.alive then return end
  if target.damage then
    target:damage(amount, from)
  elseif target == findPlayer() then
    target.health = (target.health or 3) - amount
  end
end

-- Objects without a physics body are invisible to raycasts, so check them by distance.
local function nearTarget(self)
  local targets = findAll(self.hitTag)
  local player = findPlayer()
  if player then table.insert(targets, player) end
  for _, candidate in ipairs(targets) do
    -- dist() measures straight-line distance in metres to another object
    if candidate ~= self and candidate ~= self.owner and self:dist(candidate) < self.hitRadius then
      return candidate
    end
  end
end

function Bullet:init()
  self.age = 0
end

-- dt is the seconds passed since the last frame
function Bullet:update(dt)
  self.age = self.age + dt
  if self.age > self.lifetime then
    self:destroy()
    return
  end

  local dirX, dirY, dirZ = self:forward()
  local step = self.speed * dt
  local bulletX, bulletY, bulletZ = self:worldPos()
  -- raycast() checks if the line ahead hits a physics body
  local hit = raycast(bulletX, bulletY, bulletZ, dirX, dirY, dirZ, step)
  if hit == self or (hit and hit == self.owner) then hit = nil end
  hit = hit or nearTarget(self)
  if hit then
    hurt(hit, self.power, self)
    self:destroy()
    return
  end
  self:move(dirX * step, dirY * step, dirZ * step)
end

return Bullet
