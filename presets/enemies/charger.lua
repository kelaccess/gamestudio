-- @name Charger
-- @category Enemies
-- @about Spots the player, paws the ground, then charges in a straight line; dizzy after hitting a wall.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to a bulky enemy. Trick it into charging a wall, then hit it
-- while it is dizzy (it takes double damage). Change the settings below.

local Charger = {}

-- settings (change these)
Charger.sightRange = 12
Charger.windupTime = 0.8   -- pawing time before the charge
Charger.chargeSpeed = 10
Charger.maxCharge = 15     -- metres before it gives up
Charger.dizzyTime = 2      -- stunned this long after hitting a wall
Charger.power = 2
Charger.knockback = 10
Charger.health = 6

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

function Charger:init()
  self.state, self.timer = "idle", 0
end

-- dt is the seconds passed since the last frame
function Charger:update(dt)
  self.timer = self.timer - dt
  local player = findPlayer()
  local posX, posY, posZ = self:worldPos()

  if self.state == "idle" then
    -- dist() measures straight-line distance in metres to another object
    if player and self:dist(player) < self.sightRange then
      local playerX, _, playerZ = player:worldPos()
      -- lookAt() turns the charger to face the player
      self:lookAt(playerX, posY, playerZ)
      self.state, self.timer = "windup", self.windupTime
    end
  elseif self.state == "windup" then
    self.rx = math.sin(time() * 30) * 6        -- pawing the ground
    if self.timer <= 0 then
      self.rx = 0
      local forwardX, _, forwardZ = self:forward()
      self.dirX, self.dirZ = forwardX, forwardZ
      self.state, self.travelled, self.hitDone = "charge", 0, false
      synth("jump", { freq = 120 })
    end
  elseif self.state == "charge" then
    local step = self.chargeSpeed * dt
    -- raycast() checks if there is a wall right ahead
    local hit = raycast(posX, posY, posZ, self.dirX, 0, self.dirZ, step + self.sx / 2 + 0.1)
    if hit and hit ~= self and hit ~= player then
      self.state, self.timer = "dizzy", self.dizzyTime
      synth("hit", { freq = 90 })
      return
    end
    self:move(self.dirX * step, 0, self.dirZ * step)
    self.travelled = self.travelled + step
    if player and not self.hitDone and self:dist(player) < 1.4 then
      self.hitDone = true
      hurt(player, self.power, self)
      player:impulse(self.dirX * self.knockback, self.knockback * 0.5, self.dirZ * self.knockback)
    end
    if self.travelled > self.maxCharge then self.state, self.timer = "dizzy", 0.5 end
  elseif self.state == "dizzy" then
    self.ry = self.ry + math.sin(time() * 8) * 90 * dt   -- wobbling around
    if self.timer <= 0 then self.state = "idle" end
  end
end

-- damage() is the standard function other scripts call to hurt this enemy
function Charger:damage(amount, from)
  if self.state == "dizzy" then amount = amount * 2 end
  self.health = self.health - amount
  if self.health <= 0 then
    synth("explode")
    self:destroy()
  end
end

return Charger
