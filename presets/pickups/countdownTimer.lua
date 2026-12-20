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

function Timer:update(dt)
  if self.done then
    self.wait = self.wait - dt
    if self.wait <= 0 and self.whenDone ~= "message" then
      self.wait = math.huge
      if self.whenDone == "restart" then restart() else go(self.whenDone) end
    end
    return
  end
  self.timeLeft = self.timeLeft or self.timeLimit
  local before = math.ceil(self.timeLeft)
  self.timeLeft = self.timeLeft - dt
  if math.ceil(self.timeLeft) < before and self.timeLeft < self.warnAt then
    beep("C6", 0.05)
  end
  if self.timeLeft <= 0 then
    self.timeLeft = 0
    self.done = true
    synth("lose")
  end
end

function Timer:draw()
  local w, h = screen()
  local left = self.timeLeft or self.timeLimit
  local secs = math.ceil(left)
  local label = string.format("%d:%02d", secs // 60, secs % 60)
  local color = left < self.warnAt and 8 or 7
  text(label, w / 2, 6, color, textSize() * 1.5, "center")
  if self.done then
    text(self.doneText, w / 2, h / 2 - 10, 8, textSize() * 2, "center")
  end
end

return Timer
