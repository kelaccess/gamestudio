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

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function TimeBonus:init()
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- dt (delta time) is the seconds since the last frame, keeping movement smooth at any frame rate.
function TimeBonus:update(dt)
  self.rz = self.rz + 200 * dt
end

-- onEnter runs automatically when another object enters this trigger zone.
function TimeBonus:onEnter(player)
  if self.taken or not isPlayer(player) then return end
  self.taken = true
  local foundTimer = false
  -- Any object with a running timeLeft and timeLimit is treated as a Countdown Timer.
  for _, candidate in ipairs(findAll()) do
    if type(candidate.timeLeft) == "number" and candidate.timeLimit and not candidate.done then
      candidate.timeLeft = candidate.timeLeft + self.seconds
      foundTimer = true
    end
  end
  -- score is a global number shared across all scripts.
  if not foundTimer then score = (score or 0) + self.pointsIfNoTimer end
  synth("coin", { freq = "A5" }) -- plays a built-in sound effect
  self:destroy()
end

return TimeBonus
