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
  self.t = 0
  self.recent = {}
end

function Saw:update(dt)
  self.t = self.t + dt
  local spin = "r" .. self.spinAxis
  self[spin] = (self[spin] + self.spinSpeed * dt) % 360

  local offset = (math.sin(self.t * self.travelSpeed * 2) * 0.5 + 0.5) * self.travel
  if self.travelAxis == "z" then self.z = self.startZ + offset else self.x = self.startX + offset end

  for id, t in pairs(self.recent) do
    self.recent[id] = t > dt and t - dt or nil
  end
  local victims = findAll("enemy")
  local p = findPlayer()
  if p then table.insert(victims, p) end
  local x, _, z = self:worldPos()
  for _, o in ipairs(victims) do
    if o ~= self and o.alive and not self.recent[o.id] and self:dist(o) < self.radius + 0.5 then
      self.recent[o.id] = self.cooldown
      local ox, _, oz = o:worldPos()
      local dx, dz = ox - x, oz - z
      local d = math.max(math.sqrt(dx * dx + dz * dz), 0.01)
      hurt(o, self.power, self)
      if o.alive then o:impulse(dx / d * self.knockback, self.knockback * 0.5, dz / d * self.knockback) end
      synth("hit")
    end
  end
end

return Saw
