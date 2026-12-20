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

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

local function sceneAfter(current)
  local list = scenes()
  for i, name in ipairs(list) do
    if name == current then return list[i + 1] end
  end
  return nil
end

function Goal:init()
  self:body("static", { sensor = true })
end

function Goal:onEnter(p)
  if self.reached or not isPlayer(p) then return end
  self.reached = true
  self.timer = self.delay
  local wanted = self.nextScene ~= "" and self.nextScene or sceneAfter(scene())
  -- only use it if that scene really exists
  for _, name in ipairs(scenes()) do
    if name == wanted then self.target = wanted end
  end
  synth("powerup")
end

function Goal:update(dt)
  self.ry = self.ry + 30 * dt
  if not self.reached or not self.target then return end
  self.timer = self.timer - dt
  if self.timer <= 0 then
    self.reached = false
    go(self.target)
  end
end

function Goal:draw()
  if not self.reached then return end
  local w, h = screen()
  local msg = self.target and "Level complete!" or self.winText
  text(msg, w / 2, h / 2 - 10, 10, textSize() * 2, "center")
end

return Goal
