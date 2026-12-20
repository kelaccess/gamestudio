-- @name Lives Counter
-- @category Game logic
-- @about Draws the global lives as little hearts; at 0 lives it shows "Game over" and restarts.
-- @needs nothing; Kill Zone and Health take lives away
--
-- How to use: attach to any object (an "empty" is ideal). Lives carry over between scenes.

local Lives = {}

-- settings (change these)
Lives.startLives = 3
Lives.heartColor = 8       -- PICO-8 red
Lives.restartDelay = 3     -- seconds of "Game over" before restarting

local function drawHeart(centerX, centerY, radius, color)
  circfill(centerX - radius * 0.5, centerY, radius * 0.6, color)
  circfill(centerX + radius * 0.5, centerY, radius * 0.6, color)
  for step = 0, radius do
    line(centerX - radius + step, centerY + step * 0.3, centerX, centerY + radius * 1.1, color, 1)
    line(centerX + radius - step, centerY + step * 0.3, centerX, centerY + radius * 1.1, color, 1)
  end
end

function Lives:init()
  -- lives is a global number shared with Extra Life, Health, and Kill Zone.
  lives = lives or self.startLives
  self.timer = nil
end

-- dt (delta time) is the seconds since the last frame.
function Lives:update(dt)
  lives = lives or self.startLives
  if lives <= 0 and not self.timer then
    self.timer = self.restartDelay
    synth("lose") -- plays a built-in sound effect
  end
  if self.timer then
    self.timer = self.timer - dt
    if self.timer <= 0 then restart() end -- restart resets every global, including lives
  end
end

function Lives:draw()
  local screenWidth, screenHeight = screen()
  for index = 1, math.max(lives or 0, 0) do
    drawHeart(screenWidth - 10 - (index - 1) * 14, 10, 5, self.heartColor)
  end
  if self.timer then
    text("Game over", screenWidth / 2, screenHeight / 2 - 10, 8, textSize() * 2, "center")
  end
end

return Lives
