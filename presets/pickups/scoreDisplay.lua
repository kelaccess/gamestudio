-- @name Score Display
-- @category Game logic
-- @about Draws the global score in a corner of the screen; it pops bigger whenever it goes up.
-- @needs nothing (attach to any object, an "empty" is ideal)
--
-- How to use: attach once per scene (or use Score Keeper, which also survives scene changes).

local ScoreDisplay = {}

-- settings (change these)
ScoreDisplay.label = "Score"
ScoreDisplay.corner = "left"   -- "left" or "right"
ScoreDisplay.textColor = 10    -- PICO-8 yellow
ScoreDisplay.showBest = true   -- also show the best score this session

function ScoreDisplay:init()
  -- score is a global number shared across all scripts (such as Coin and Gem).
  score = score or 0
  self.shown = score
  self.pop = 0
end

-- dt (delta time) is the seconds since the last frame.
function ScoreDisplay:update(dt)
  score = score or 0
  if score > self.shown then self.pop = 1 end
  self.shown = score
  -- bestScore is a global number that tracks the highest score this session.
  bestScore = math.max(bestScore or 0, score)
  self.pop = math.max(self.pop - dt * 4, 0)
end

function ScoreDisplay:draw()
  local screenWidth = screen()
  local size = textSize() * (1.5 + self.pop * 0.5)
  local textX = self.corner == "right" and screenWidth - 6 or 6
  text(self.label .. ": " .. self.shown, textX, 6, self.textColor, size, self.corner)
  if self.showBest then
    text("Best: " .. (bestScore or 0), textX, 6 + textSize() * 2, 6, nil, self.corner)
  end
end

return ScoreDisplay
