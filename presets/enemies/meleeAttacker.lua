-- @name Melee Attacker
-- @category Enemies
-- @about Walks up to the player, winds up with a shake, then lunges forward to hit.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to an enemy. The wind-up gives the player a moment to
-- dodge. The lunge stops at walls. Change the settings below.

local Melee = {}

-- settings (change these)
Melee.sightRange = 10    -- notices the player inside this distance
Melee.speed = 2          -- walking speed
Melee.lungeRange = 3     -- starts the attack this close
Melee.windupTime = 0.5   -- shake time before the lunge
Melee.lungeSpeed = 12
Melee.lungeTime = 0.25
Melee.restTime = 1       -- breather after each lunge
Melee.power = 1
Melee.knockback = 6      -- push given to the player on a hit
Melee.health = 3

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

function Melee:init()
  self.state = "walk"
  self.timer = 0
  self.dirX, self.dirZ = 0, -1
end

function Melee:update(dt)
  self.timer = self.timer - dt
  local p = findPlayer()
  local x, y, z = self:worldPos()

  if self.state == "walk" then
    if not p or self:dist(p) > self.sightRange then return end
    local px, _, pz = p:worldPos()
    local dx, dz = px - x, pz - z
    local d = math.max(math.sqrt(dx * dx + dz * dz), 0.01)
    self.dirX, self.dirZ = dx / d, dz / d
    self:lookAt(px, y, pz)
    if d < self.lungeRange then
      self.state, self.timer = "windup", self.windupTime
    else
      self:move(self.dirX * self.speed * dt, 0, self.dirZ * self.speed * dt)
    end
  elseif self.state == "windup" then
    self.rz = math.sin(time() * 60) * 8       -- trembling before the strike
    if self.timer <= 0 then
      self.rz = 0
      self.state, self.timer, self.hitDone = "lunge", self.lungeTime, false
      synth("jump", { freq = 180 })
    end
  elseif self.state == "lunge" then
    local step = self.lungeSpeed * dt
    local hit = raycast(x, y, z, self.dirX, 0, self.dirZ, step + 0.6)
    if hit and hit ~= self and hit ~= p then self.timer = 0 end   -- bumped a wall
    if self.timer > 0 then self:move(self.dirX * step, 0, self.dirZ * step) end
    if p and not self.hitDone and self:dist(p) < 1.3 then
      self.hitDone = true
      hurt(p, self.power, self)
      p:impulse(self.dirX * self.knockback, self.knockback * 0.5, self.dirZ * self.knockback)
      synth("hit")
    end
    if self.timer <= 0 then self.state, self.timer = "rest", self.restTime end
  elseif self.timer <= 0 then
    self.state = "walk"
  end
end

function Melee:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    synth("explode")
    self:destroy()
  end
end

return Melee
