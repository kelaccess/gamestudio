-- @name Turret
-- @category Enemies
-- @about Slowly turns to face the player and fires bullets when it has them lined up.
-- @needs nothing (best as a static object; bullets are made by the script)
--
-- How to use: attach to a cube or cylinder. The turret's front is its -Z side.
-- Bullets fly straight, hurt what they hit and disappear. Change the settings below.

local Turret = {}

-- settings (change these)
Turret.range = 15          -- only shoots at players inside this distance
Turret.turnSpeed = 90      -- degrees per second
Turret.aimAngle = 10       -- fires when it faces the player within this many degrees
Turret.fireRate = 1        -- shots per second
Turret.bulletSpeed = 12
Turret.bulletLife = 2      -- seconds before a bullet fizzles out
Turret.maxBullets = 10     -- never more bullets than this at once
Turret.bulletColor = 0xff4040
Turret.power = 1           -- damage per bullet
Turret.health = 5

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

-- Moves each active bullet forward; dt is the seconds passed since the last frame.
local function moveBullets(self, dt)
  for index = #self.bullets, 1, -1 do
    local bullet = self.bullets[index]
    local step = self.bulletSpeed * dt
    local bulletX, bulletY, bulletZ = bullet.obj:pos()
    -- raycast() checks if the line ahead hits a physics body
    local hit = raycast(bulletX, bulletY, bulletZ, bullet.dirX, bullet.dirY, bullet.dirZ, step)
    if hit == self then hit = nil end
    bullet.life = bullet.life - dt
    if hit or bullet.life <= 0 or not bullet.obj.alive then
      hurt(hit, self.power, self)
      bullet.obj:destroy()
      table.remove(self.bullets, index)
    else
      bullet.obj:setPos(bulletX + bullet.dirX * step, bulletY + bullet.dirY * step, bulletZ + bullet.dirZ * step)
    end
  end
end

function Turret:init()
  self.bullets = {}
  self.reload = 0
end

-- dt is the seconds passed since the last frame
function Turret:update(dt)
  self.reload = math.max(0, self.reload - dt)
  local player = findPlayer()
  -- dist() measures straight-line distance in metres to another object
  if player and self:dist(player) < self.range then
    local turretX, turretY, turretZ = self:worldPos()
    local playerX, playerY, playerZ = player:worldPos()
    local targetYaw = math.deg(math.atan(turretX - playerX, turretZ - playerZ))  -- the angle that faces the player
    local yawDiff = (targetYaw - self.ry + 180) % 360 - 180
    self.ry = self.ry + clamp(yawDiff, -self.turnSpeed * dt, self.turnSpeed * dt)

    if math.abs(yawDiff) < self.aimAngle and self.reload <= 0 and #self.bullets < self.maxBullets then
      self.reload = 1 / self.fireRate
      local forwardX, _, forwardZ = self:forward()
      local muzzleX, muzzleY, muzzleZ = turretX + forwardX, turretY, turretZ + forwardZ   -- muzzle just in front of the turret
      local dirX, dirY, dirZ = playerX - muzzleX, playerY - muzzleY, playerZ - muzzleZ
      local length = math.max(math.sqrt(dirX * dirX + dirY * dirY + dirZ * dirZ), 0.01)
      local bulletObj = spawn("sphere", {
        x = muzzleX,
        y = muzzleY,
        z = muzzleZ,
        scale = 0.25,
        color = self.bulletColor,
        unlit = true,
      })
      table.insert(self.bullets, {
        obj = bulletObj,
        dirX = dirX / length,
        dirY = dirY / length,
        dirZ = dirZ / length,
        life = self.bulletLife,
      })
      synth("laser")
    end
  end
  moveBullets(self, dt)
end

-- damage() is the standard function other scripts call to hurt this turret
function Turret:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    for _, bullet in ipairs(self.bullets) do bullet.obj:destroy() end
    synth("explode")
    self:destroy()
  end
end

return Turret
