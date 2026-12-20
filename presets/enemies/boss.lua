-- @name Boss
-- @category Enemies
-- @about A boss with three phases: it circles and shoots, then sprays bullets, then chases you.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to a big object in an arena. It circles the spot it starts
-- next to and shows a health bar at the top of the screen while you are near.
-- Hurt it with anything that calls boss:damage(n). Change the settings below.

local Boss = {}

-- settings (change these)
Boss.title = "THE BIG CUBE"
Boss.health = 30
Boss.phase2At = 0.66     -- phase 2 starts below this much health (0-1)
Boss.phase3At = 0.33     -- phase 3 starts below this much health
Boss.circleRadius = 6
Boss.chaseSpeed = 3      -- phase 3 walking speed
Boss.bulletSpeed = 10
Boss.maxBullets = 40
Boss.bulletColor = 0xff66cc
Boss.power = 1
Boss.barRange = 30       -- shows the health bar while the player is this close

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

-- Fires one bullet along the ground, turned `angleOffset` degrees from the player direction.
local function fire(self, targetX, targetZ, angleOffset)
  if #self.bullets >= self.maxBullets then return end
  local bossX, bossY, bossZ = self:worldPos()
  local aimAngle = math.atan(targetZ - bossZ, targetX - bossX) + math.rad(angleOffset)
  local dirX, dirZ = math.cos(aimAngle), math.sin(aimAngle)
  local bulletObj = spawn("sphere", {
    x = bossX + dirX * 1.5,
    y = bossY,
    z = bossZ + dirZ * 1.5,
    scale = 0.35,
    color = self.bulletColor,
    unlit = true,
  })
  table.insert(self.bullets, { obj = bulletObj, dirX = dirX, dirZ = dirZ, life = 3 })
end

-- Moves each active bullet forward; dt is the seconds passed since the last frame.
local function moveBullets(self, dt)
  for index = #self.bullets, 1, -1 do
    local bullet = self.bullets[index]
    local step = self.bulletSpeed * dt
    local bulletX, bulletY, bulletZ = bullet.obj:pos()
    -- raycast() checks if a line ahead hits a physics body
    local hit = raycast(bulletX, bulletY, bulletZ, bullet.dirX, 0, bullet.dirZ, step)
    if hit == self then hit = nil end
    bullet.life = bullet.life - dt
    if hit or bullet.life <= 0 or not bullet.obj.alive then
      hurt(hit, self.power, self)
      bullet.obj:destroy()
      table.remove(self.bullets, index)
    else
      bullet.obj:setPos(bulletX + bullet.dirX * step, bulletY, bulletZ + bullet.dirZ * step)
    end
  end
end

function Boss:init()
  self.maxHealth = self.health
  self.homeX, self.homeZ = self.x - self.circleRadius, self.z
  self.angle, self.phase, self.reload, self.pause = 0, 1, 2, 0
  self.bullets = {}
  self.baseColor = self.color
end

-- dt is the seconds passed since the last frame
function Boss:update(dt)
  moveBullets(self, dt)
  self.reload = self.reload - dt
  if self.pause > 0 then                      -- roaring between phases
    self.pause = self.pause - dt
    self.color = (time() % 0.2 < 0.1) and 0xffffff or self.baseColor
    if self.pause <= 0 then self.color = self.phase == 3 and 0xff3030 or self.baseColor end
    return
  end

  local player = findPlayer()
  local targetX, targetZ = self.homeX, self.homeZ
  if player then
    local playerY
    targetX, playerY, targetZ = player:worldPos()
  end

  if self.phase < 3 then
    self.angle = self.angle + dt * (self.phase == 1 and 0.5 or 0.9)
    self.x = self.homeX + math.cos(self.angle) * self.circleRadius
    self.z = self.homeZ + math.sin(self.angle) * self.circleRadius
  -- dist() measures straight-line distance in metres to another object
  elseif player and self:dist(player) > 2.5 then
    local dirX, dirZ = targetX - self.x, targetZ - self.z
    local distance = math.max(math.sqrt(dirX * dirX + dirZ * dirZ), 0.01)
    self:move(dirX / distance * self.chaseSpeed * dt, 0, dirZ / distance * self.chaseSpeed * dt)
  end
  -- lookAt() rotates the boss to face the target point
  self:lookAt(targetX, self.y, targetZ)

  if player and self.reload <= 0 then
    if self.phase == 1 then
      fire(self, targetX, targetZ, 0)
      self.reload = 1.2
    elseif self.phase == 2 then
      for spreadAngle = -30, 30, 15 do fire(self, targetX, targetZ, spreadAngle) end
      self.reload = 1.4
    else
      for spreadAngle = 0, 315, 45 do fire(self, targetX, targetZ, spreadAngle) end
      self.reload = 2
    end
    synth("laser")
  end
end

-- damage() is the standard function other scripts call to hurt the boss
function Boss:damage(amount, from)
  if self.pause > 0 then return end           -- can't be hurt while roaring
  self.health = self.health - amount
  local healthFraction = self.health / self.maxHealth
  local newPhase = healthFraction < self.phase3At and 3 or healthFraction < self.phase2At and 2 or 1
  if self.health <= 0 then
    for _, bullet in ipairs(self.bullets) do bullet.obj:destroy() end
    synth("explode")
    self:destroy()
  elseif newPhase > self.phase then
    self.phase, self.pause = newPhase, 1
    synth("powerup")
  end
end

function Boss:draw()
  local player = findPlayer()
  if not player or self:dist(player) > self.barRange then return end
  local screenWidth = screen()
  text(self.title, screenWidth / 2, 4, 7, nil, "center")
  bar(screenWidth * 0.2, 14, screenWidth * 0.6, 5, self.health / self.maxHealth, 8, 1)
end

return Boss
