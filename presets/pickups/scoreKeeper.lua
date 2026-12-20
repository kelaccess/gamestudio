-- @name Score Keeper
-- @category Game logic
-- @about Survives scene changes (keep = true): holds score, lives and keys and draws them on every level.
-- @needs nothing; put one in your first scene (extra copies in later scenes remove themselves)
--
-- How to use: attach to an "empty" in the first scene. It remembers the score you had
-- when each level started, so restartLevel() can undo points earned on a failed try.

local Keeper = {}

-- settings (change these)
Keeper.startLives = 3
Keeper.resetKeysEachScene = true  -- keys only open doors in the level they were found in

function Keeper:init()
  -- Only one keeper at a time: a copy placed in a later scene removes itself.
  if scoreKeeper and scoreKeeper.alive and scoreKeeper ~= self then
    self:destroy()
    return
  end
  scoreKeeper = self
  self.keep = true -- keeps this object alive when switching scenes with go()
  -- score, lives, and keys are globals shared across all scripts.
  score = score or 0
  lives = lives or self.startLives
  keys = keys or {}
  self.level = scene()
  self.levelStartScore = score
end

-- dt (delta time) is the seconds since the last frame.
function Keeper:update(dt)
  if scene() ~= self.level then
    -- A new scene was loaded.
    self.level = scene()
    self.levelStartScore = score
    if self.resetKeysEachScene then keys = {} end
  end
end

-- Call scoreKeeper:restartLevel() to replay the current scene with its starting score.
function Keeper:restartLevel()
  score = self.levelStartScore
  go(scene()) -- reloads the current scene by name
end

function Keeper:draw()
  text("Score: " .. (score or 0), 6, 6, 10, textSize() * 1.5)
  text("Lives: " .. (lives or 0) .. "   Level: " .. self.level, 6, 6 + textSize() * 2, 7)
end

return Keeper
