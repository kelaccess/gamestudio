-- @name Lead Shooter
-- @category Enemies
-- @about A sharpshooter that aims where the player is going to be, not where they are.
-- @needs nothing (bullets are made by the script)
--
-- How to use: attach to a gun or guard. Running in a straight line is no longer
-- safe; change direction to dodge. Change the settings below.

local Shooter = {}

-- settings (change these)
Shooter.range = 18
Shooter.fireRate = 0.8     -- shots per second
Shooter.lead = 1           -- 0 = aim at the player, 1 = aim fully ahead of them
Shooter.bulletSpeed = 14
Shooter.bulletLife = 2
Shooter.maxBullets = 8
Shooter.bulletColor = 0xffaa20
Shooter.power = 1
Shooter.health = 3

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

function Shooter:init()
  self.bullets = {}
  self.reload = 1
  self.velX, self.velY, self.velZ = 0, 0, 0     -- the player's measured velocity
end

-- dt is the seconds passed since the last frame
function Shooter:update(dt)
  moveBullets(self, dt)
  self.reload = self.reload - dt
  local player = findPlayer()
  if not player or dt <= 0 then return end

  -- measure how fast the player moves (works with or without a physics body)
  -- worldPos() gives the player's actual position in the 3D scene
  local playerX, playerY, playerZ = player:worldPos()
  if self.lastX then
    local blend = math.min(1, dt * 8)
    self.velX = lerp(self.velX, (playerX - self.lastX) / dt, blend)
    self.velY = lerp(self.velY, (playerY - self.lastY) / dt, blend)
    self.velZ = lerp(self.velZ, (playerZ - self.lastZ) / dt, blend)
  end
  self.lastX, self.lastY, self.lastZ = playerX, playerY, playerZ
  -- dist() measures straight-line distance in metres to another object
  if self:dist(player) > self.range then return end

  -- guess the flight time, then where the player will be by then (twice, to refine it)
  local shooterX, shooterY, shooterZ = self:worldPos()
  local aimX, aimY, aimZ = playerX, playerY, playerZ
  for _ = 1, 2 do
    local flightTime = math.sqrt((aimX - shooterX) ^ 2 + (aimY - shooterY) ^ 2 + (aimZ - shooterZ) ^ 2) / self.bulletSpeed * self.lead
    aimX = playerX + self.velX * flightTime
    aimY = playerY + math.max(self.velY, 0) * flightTime
    aimZ = playerZ + self.velZ * flightTime
  end
  -- lookAt() rotates the shooter to face the predicted aim point
  self:lookAt(aimX, shooterY, aimZ)

  if self.reload <= 0 and #self.bullets < self.maxBullets then
    self.reload = 1 / self.fireRate
    local forwardX, _, forwardZ = self:forward()
    local muzzleX, muzzleY, muzzleZ = shooterX + forwardX, shooterY, shooterZ + forwardZ
    local dirX, dirY, dirZ = aimX - muzzleX, aimY - muzzleY, aimZ - muzzleZ
    local length = math.max(math.sqrt(dirX * dirX + dirY * dirY + dirZ * dirZ), 0.01)
    local bulletObj = spawn("sphere", {
      x = muzzleX,
      y = muzzleY,
      z = muzzleZ,
      scale = 0.2,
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
    synth("laser", { freq = 900 })
  end
end

-- damage() is the standard function other scripts call to hurt this enemy
function Shooter:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    for _, bullet in ipairs(self.bullets) do bullet.obj:destroy() end
    synth("explode")
    self:destroy()
  end
end

return Shooter
