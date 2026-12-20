-- @name Saw Blade
-- @category Combat
-- @about A spinning blade that slides back and forth and hurts anything it touches.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to a flat cylinder. For a blade standing upright set its
-- rotation in the editor (for example rx = 90) and pick the spin axis below.
-- Change the settings below.

local Saw = {}

-- settings (change these)
Saw.spinSpeed = 720       -- degrees per second
Saw.spinAxis = "y"        -- "x", "y" or "z"
Saw.travel = 4            -- metres it slides (0 = stays put)
Saw.travelAxis = "x"      -- "x" or "z"
Saw.travelSpeed = 1       -- how quickly it slides back and forth
Saw.radius = 1            -- how close counts as a cut
Saw.power = 1
Saw.knockback = 7
Saw.cooldown = 0.6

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

function Saw:init()
  self.startX, self.startZ = self.x, self.z
  self.elapsedTime = 0
  self.recent = {}
end

-- dt is the seconds passed since the last frame
function Saw:update(dt)
  self.elapsedTime = self.elapsedTime + dt
  local spinProp = "r" .. self.spinAxis
  self[spinProp] = (self[spinProp] + self.spinSpeed * dt) % 360

  local offset = (math.sin(self.elapsedTime * self.travelSpeed * 2) * 0.5 + 0.5) * self.travel
  if self.travelAxis == "z" then self.z = self.startZ + offset else self.x = self.startX + offset end

  for id, waitTime in pairs(self.recent) do
    self.recent[id] = waitTime > dt and waitTime - dt or nil
  end
  local victims = findAll("enemy")
  local player = findPlayer()
  if player then table.insert(victims, player) end
  local sawX, _, sawZ = self:worldPos()
  for _, victim in ipairs(victims) do
    -- dist() measures straight-line distance in metres to another object
    if victim ~= self and victim.alive and not self.recent[victim.id] and self:dist(victim) < self.radius + 0.5 then
      self.recent[victim.id] = self.cooldown
      local victimX, _, victimZ = victim:worldPos()
      local dirX, dirZ = victimX - sawX, victimZ - sawZ
      local distance = math.max(math.sqrt(dirX * dirX + dirZ * dirZ), 0.01)
      hurt(victim, self.power, self)
      -- impulse() gives a physics body a sudden push
      if victim.alive then
        victim:impulse(dirX / distance * self.knockback, self.knockback * 0.5, dirZ / distance * self.knockback)
      end
      synth("hit")
    end
  end
end

return Saw
