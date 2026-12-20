-- @name Slime
-- @category Enemies
-- @about Hops toward the player in little jumps and hurts them on contact.
-- @needs a character body (added for you when addBody is true)
--
-- How to use: attach to a squat cube or sphere sitting on the floor. When the
-- player is out of sight it hops around at random. Change the settings below.

local Slime = {}

-- settings (change these)
Slime.addBody = true      -- give it a character body in init
Slime.hopEvery = 1.2      -- seconds between hops
Slime.hopSpeed = 4        -- sideways speed of a hop
Slime.jumpSpeed = 7       -- upward speed of a hop
Slime.sightRange = 10
Slime.power = 1
Slime.health = 2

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

function Slime:init()
  if self.addBody then self:body("character", { shape = "box" }) end
  self.timer = rnd(self.hopEvery)
  self.airborne = false
  self.cooldown = 0
end

-- dt is the seconds passed since the last frame
function Slime:update(dt)
  self.timer = self.timer - dt
  self.cooldown = math.max(0, self.cooldown - dt)
  local grounded = self:grounded()
  local player = findPlayer()

  if grounded and self.airborne then        -- just landed: stop sliding
    self.airborne = false
    -- nil keeps the current vertical (Y) velocity unchanged
    self:setVel(0, nil, 0)
  elseif not grounded then
    self.airborne = true
  end

  if grounded and self.timer <= 0 then
    local dirX, dirZ
    -- dist() measures straight-line distance in metres to another object
    if player and self:dist(player) < self.sightRange then
      local slimeX, _, slimeZ = self:worldPos()
      local playerX, _, playerZ = player:worldPos()
      dirX, dirZ = playerX - slimeX, playerZ - slimeZ
    else
      local randomAngle = rnd(math.pi * 2)
      dirX, dirZ = math.cos(randomAngle), math.sin(randomAngle)
    end
    local distance = math.max(math.sqrt(dirX * dirX + dirZ * dirZ), 0.01)
    self:setVel(dirX / distance * self.hopSpeed, self.jumpSpeed, dirZ / distance * self.hopSpeed)
    -- lookAt() rotates the slime to face the direction of the hop
    self:lookAt(self.x + dirX, self.y, self.z + dirZ)
    synth{ wave = "sine", freq = 220, slide = 600, dur = 0.12, vol = 0.2 }
    self.timer = self.hopEvery + rnd(0.4)
  end

  if player and self.cooldown <= 0 and (self:touching(player) or self:dist(player) < 1.1) then
    hurt(player, self.power, self)
    synth("hit")
    self.cooldown = 1
  end
end

-- damage() is the standard function other scripts call to hurt this enemy
function Slime:damage(amount, from)
  self.health = self.health - amount
  if self.health <= 0 then
    synth{ wave = "noise", freq = 300, slide = -600, dur = 0.25, vol = 0.3 }
    self:destroy()
  end
end

return Slime
