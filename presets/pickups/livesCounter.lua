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

local function heart(x, y, r, color)
  circfill(x - r * 0.5, y, r * 0.6, color)
  circfill(x + r * 0.5, y, r * 0.6, color)
  for i = 0, r do
    line(x - r + i, y + i * 0.3, x, y + r * 1.1, color, 1)
    line(x + r - i, y + i * 0.3, x, y + r * 1.1, color, 1)
  end
end

function Lives:init()
  lives = lives or self.startLives
  self.timer = nil
end

function Lives:update(dt)
  lives = lives or self.startLives
  if lives <= 0 and not self.timer then
    self.timer = self.restartDelay
    synth("lose")
  end
  if self.timer then
    self.timer = self.timer - dt
    if self.timer <= 0 then restart() end -- restart resets every global, lives too
  end
end

function Lives:draw()
  local w, h = screen()
  for i = 1, math.max(lives or 0, 0) do
    heart(w - 10 - (i - 1) * 14, 10, 5, self.heartColor)
  end
  if self.timer then
    text("Game over", w / 2, h / 2 - 10, 8, textSize() * 2, "center")
  end
end

return Lives
