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
  local player = findPlayer()
  -- dist() measures straight-line distance in metres to another object
  if player and self:dist(player) < self.triggerRange then return true end
  if self.triggerTag ~= "" then
    for _, candidate in ipairs(findAll(self.triggerTag)) do
      if candidate ~= self and self:dist(candidate) < self.triggerRange then return true end
    end
  end
  return false
end

function Mine:init()
  self.armLeft = self.armTime
  self.countdown = nil
end

-- dt is the seconds passed since the last frame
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
  local mineX, mineY, mineZ = self:worldPos()
  synth("explode")
  for _, other in ipairs(findAll()) do
    if other ~= self and other.alive then
      local distance = other:dist(mineX, mineY, mineZ)
      if distance < self.radius then
        local otherX, _, otherZ = other:worldPos()
        local closeness = 1 - distance / self.radius
        local pushScale = self.force * closeness / math.max(distance, 0.1)
        -- impulse() gives a physics body a sudden push
        other:impulse((otherX - mineX) * pushScale, self.force * closeness, (otherZ - mineZ) * pushScale)
        hurt(other, self.power, self)
      end
    end
  end
  self:destroy()
end

return Mine
