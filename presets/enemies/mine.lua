-- @name Mine
-- @category Combat
-- @about Sits quietly on the ground and explodes when the player (or an enemy) steps close.
-- @needs nothing
--
-- How to use: attach to a flat cylinder on the floor. It arms itself after a
-- short moment, beeps when triggered and blows up right after. Change the settings below.

local Mine = {}

-- settings (change these)
Mine.armTime = 1         -- seconds before it becomes live
Mine.triggerRange = 1.5  -- how close something must get
Mine.triggerTag = ""     -- also triggered by objects with this tag ("" = player only)
Mine.delay = 0.4         -- time between the beep and the bang
Mine.radius = 3          -- blast reach
Mine.force = 10          -- push given to bodies in the blast
Mine.power = 2           -- damage dealt in the blast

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

local function somethingNear(self)
  local p = findPlayer()
  if p and self:dist(p) < self.triggerRange then return true end
  if self.triggerTag ~= "" then
    for _, o in ipairs(findAll(self.triggerTag)) do
      if o ~= self and self:dist(o) < self.triggerRange then return true end
    end
  end
  return false
end

function Mine:init()
  self.armLeft = self.armTime
  self.countdown = nil
end

function Mine:update(dt)
  if self.armLeft > 0 then
    self.armLeft = self.armLeft - dt
    return
  end
  if not self.countdown then
    self.emissive = (time() % 1 < 0.1) and 1 or 0   -- small idle blink
    if somethingNear(self) then
      self.countdown = self.delay
      self.emissive = 1
      synth("blip", { freq = 1200 })
    end
    return
  end

  self.countdown = self.countdown - dt
  if self.countdown > 0 then return end
  local x, y, z = self:worldPos()
  synth("explode")
  for _, o in ipairs(findAll()) do
    if o ~= self and o.alive then
      local d = o:dist(x, y, z)
      if d < self.radius then
        local ox, _, oz = o:worldPos()
        local closeness = 1 - d / self.radius
        local k = self.force * closeness / math.max(d, 0.1)
        o:impulse((ox - x) * k, self.force * closeness, (oz - z) * k)
        hurt(o, self.power, self)
      end
    end
  end
  self:destroy()
end

return Mine
