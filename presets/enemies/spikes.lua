-- @name Spikes
-- @category Combat
-- @about A hazard that hurts the player on touch and bounces them back up.
-- @needs nothing (a static body works too)
--
-- How to use: attach to a flat box (or a row of cones) on the floor. Anything
-- standing on or walking into its box gets hurt. Change the settings below.

local Spikes = {}

-- settings (change these)
Spikes.power = 1          -- damage per touch
Spikes.cooldown = 0.8     -- seconds before the same victim can be hurt again
Spikes.bounce = 8         -- upward kick given to the victim (0 = none)
Spikes.hurtsEnemies = false   -- also hurt objects tagged "enemy"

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

-- Is the object standing on or pushing into the spike box?
local function isTouching(self, target)
  if self:touching(target) then return true end
  -- worldPos() gives each object's actual position in the 3D scene
  local spikeX, spikeY, spikeZ = self:worldPos()
  local targetX, targetY, targetZ = target:worldPos()
  return math.abs(targetX - spikeX) < self.sx / 2 + 0.4
    and math.abs(targetZ - spikeZ) < self.sz / 2 + 0.4
    and targetY > spikeY - 0.5 and targetY < spikeY + self.sy / 2 + 1.1
end

function Spikes:init()
  self.recent = {}   -- victim id -> time left before it can be hurt again
end

-- dt is the seconds passed since the last frame
function Spikes:update(dt)
  for id, waitTime in pairs(self.recent) do
    self.recent[id] = waitTime > dt and waitTime - dt or nil
  end

  local victims = {}
  local player = findPlayer()
  if player then victims[1] = player end
  if self.hurtsEnemies then
    for _, enemy in ipairs(findAll("enemy")) do table.insert(victims, enemy) end
  end

  for _, victim in ipairs(victims) do
    if victim.alive and not self.recent[victim.id] and isTouching(self, victim) then
      self.recent[victim.id] = self.cooldown
      -- hurt() calls victim:damage() if it exists
      hurt(victim, self.power, self)
      -- nil leaves the current horizontal (X and Z) velocity unchanged
      if victim.alive and self.bounce > 0 then victim:setVel(nil, self.bounce, nil) end
      synth("hit")
    end
  end
end

return Spikes
