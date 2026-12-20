-- @name Goal Flag
-- @category Game logic
-- @about The finish line: touching it goes to the next scene, or shows "You win" on the last one.
-- @needs nothing (scenes are taken in the order scenes() lists them)
--
-- How to use: attach to a flag or pole. Set nextScene to pick a scene by name instead.

local Goal = {}

-- settings (change these)
Goal.nextScene = ""     -- "" = the scene after this one in the list
Goal.delay = 1.5        -- seconds to celebrate before switching
Goal.winText = "You win!"

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

local function sceneAfter(currentScene)
  local sceneList = scenes()
  for index, sceneName in ipairs(sceneList) do
    if sceneName == currentScene then return sceneList[index + 1] end
  end
  return nil
end

function Goal:init()
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- onEnter runs automatically when another object enters this trigger zone.
function Goal:onEnter(player)
  if self.reached or not isPlayer(player) then return end
  self.reached = true
  self.timer = self.delay
  local nextSceneName = self.nextScene ~= "" and self.nextScene or sceneAfter(scene())
  -- Only use the target scene if it actually exists in the project.
  for _, sceneName in ipairs(scenes()) do
    if sceneName == nextSceneName then self.target = nextSceneName end
  end
  synth("powerup") -- plays a built-in sound effect
end

-- dt (delta time) is the seconds since the last frame.
function Goal:update(dt)
  self.ry = self.ry + 30 * dt
  if not self.reached or not self.target then return end
  self.timer = self.timer - dt
  if self.timer <= 0 then
    self.reached = false
    go(self.target) -- loads the next scene by name
  end
end

function Goal:draw()
  if not self.reached then return end
  local screenWidth, screenHeight = screen()
  local message = self.target and "Level complete!" or self.winText
  text(message, screenWidth / 2, screenHeight / 2 - 10, 10, textSize() * 2, "center")
end

return Goal
