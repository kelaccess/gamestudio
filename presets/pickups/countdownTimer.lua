-- @name Countdown Timer
-- @category Game logic
-- @about Shows a countdown at the top of the screen; at zero it restarts, shows a message or changes scene.
-- @needs nothing (attach to any object, an "empty" is ideal)
--
-- How to use: set timeLimit and whenDone:
--   "restart" = start the game over, "message" = just show doneText,
--   anything else = the name of a scene to go to.
-- Other scripts can add time: timerObject.timeLeft = timerObject.timeLeft + 10

local Timer = {}

-- settings (change these)
Timer.timeLimit = 60       -- seconds
Timer.whenDone = "restart"
Timer.doneText = "Time's up!"
Timer.warnAt = 10          -- turns red and ticks below this many seconds

function Timer:init()
  self.done = false
  self.wait = 2  -- seconds the message stays before restarting / switching
end

-- dt (delta time) is the seconds since the last frame, keeping the timer accurate.
function Timer:update(dt)
  if self.done then
    self.wait = self.wait - dt
    if self.wait <= 0 and self.whenDone ~= "message" then
      self.wait = math.huge
      -- restart() resets the whole game; go() loads another scene by name.
      if self.whenDone == "restart" then restart() else go(self.whenDone) end
    end
    return
  end
  self.timeLeft = self.timeLeft or self.timeLimit
  local previousSecond = math.ceil(self.timeLeft)
  self.timeLeft = self.timeLeft - dt
  if math.ceil(self.timeLeft) < previousSecond and self.timeLeft < self.warnAt then
    beep("C6", 0.05) -- short warning tick each second near zero
  end
  if self.timeLeft <= 0 then
    self.timeLeft = 0
    self.done = true
    synth("lose") -- plays a built-in sound effect
  end
end

function Timer:draw()
  local screenWidth, screenHeight = screen()
  local timeLeft = self.timeLeft or self.timeLimit
  local totalSeconds = math.ceil(timeLeft)
  local label = string.format("%d:%02d", totalSeconds // 60, totalSeconds % 60)
  local textColor = timeLeft < self.warnAt and 8 or 7
  text(label, screenWidth / 2, 6, textColor, textSize() * 1.5, "center")
  if self.done then
    text(self.doneText, screenWidth / 2, screenHeight / 2 - 10, 8, textSize() * 2, "center")
  end
end

return Timer
