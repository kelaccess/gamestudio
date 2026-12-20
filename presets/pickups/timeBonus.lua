-- @name Time Bonus
-- @category Pickups
-- @about Adds seconds to every Countdown Timer in the scene when the player touches it.
-- @needs a Countdown Timer (without one it just gives a few points instead)
--
-- How to use: attach to a small object (a clock, a cylinder) and set seconds.

local TimeBonus = {}

-- settings (change these)
TimeBonus.seconds = 10
TimeBonus.pointsIfNoTimer = 2

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

function TimeBonus:init()
  self:body("static", { sensor = true })
end

function TimeBonus:update(dt)
  self.rz = self.rz + 200 * dt
end

function TimeBonus:onEnter(p)
  if self.taken or not isPlayer(p) then return end
  self.taken = true
  local found = false
  -- any object with a running timeLeft is a Countdown Timer
  for _, o in ipairs(findAll()) do
    if type(o.timeLeft) == "number" and o.timeLimit and not o.done then
      o.timeLeft = o.timeLeft + self.seconds
      found = true
    end
  end
  if not found then score = (score or 0) + self.pointsIfNoTimer end
  synth("coin", { freq = "A5" })
  self:destroy()
end

return TimeBonus
