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
  -- only one keeper at a time: a copy placed in a later scene steps aside
  if scoreKeeper and scoreKeeper.alive and scoreKeeper ~= self then
    self:destroy()
    return
  end
  scoreKeeper = self
  self.keep = true
  score = score or 0
  lives = lives or self.startLives
  keys = keys or {}
  self.level = scene()
  self.levelStartScore = score
end

function Keeper:update(dt)
  if scene() ~= self.level then
    -- a new scene was loaded
    self.level = scene()
    self.levelStartScore = score
    if self.resetKeysEachScene then keys = {} end
  end
end

-- call scoreKeeper:restartLevel() to replay the current scene with the score it started with
function Keeper:restartLevel()
  score = self.levelStartScore
  go(scene())
end

function Keeper:draw()
  text("Score: " .. (score or 0), 6, 6, 10, textSize() * 1.5)
  text("Lives: " .. (lives or 0) .. "   Level: " .. self.level, 6, 6 + textSize() * 2, 7)
end

return Keeper
