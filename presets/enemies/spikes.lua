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
local function isTouching(self, o)
  if self:touching(o) then return true end
  local x, y, z = self:worldPos()
  local ox, oy, oz = o:worldPos()
  return math.abs(ox - x) < self.sx / 2 + 0.4
    and math.abs(oz - z) < self.sz / 2 + 0.4
    and oy > y - 0.5 and oy < y + self.sy / 2 + 1.1
end

function Spikes:init()
  self.recent = {}   -- victim id -> time left before it can be hurt again
end

function Spikes:update(dt)
  for id, t in pairs(self.recent) do
    self.recent[id] = t > dt and t - dt or nil
  end

  local victims = {}
  local p = findPlayer()
  if p then victims[1] = p end
  if self.hurtsEnemies then
    for _, o in ipairs(findAll("enemy")) do table.insert(victims, o) end
  end

  for _, o in ipairs(victims) do
    if o.alive and not self.recent[o.id] and isTouching(self, o) then
      self.recent[o.id] = self.cooldown
      hurt(o, self.power, self)
      if o.alive and self.bounce > 0 then o:setVel(nil, self.bounce, nil) end
      synth("hit")
    end
  end
end

return Spikes
