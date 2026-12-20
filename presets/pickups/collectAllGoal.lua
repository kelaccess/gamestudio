-- @name Collect-All Goal
-- @category Game logic
-- @about [Beta, untested] Shows how many tagged items are left and opens the goal when all are collected.
-- @needs items with a tag (Coin tags itself "coin"); optional next scene name
--
-- How to use: attach to an empty or to the exit object. While items remain this
-- object is hidden; once the last one is collected it appears, and touching it
-- goes to the next scene (if one is set).

local CollectAllGoal = {}

-- settings (change these)
CollectAllGoal.itemTag = "coin"
CollectAllGoal.nextScene = ""     -- scene to go to when touched ("" = stay)
CollectAllGoal.showCounter = true
CollectAllGoal.sound = "powerup"

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function CollectAllGoal:init()
  self.open = false
  self.visible = false
  self:body("static", { sensor = true })
end

function CollectAllGoal:update(dt)
  self.left = #findAll(self.itemTag)
  if not self.open and self.left == 0 then
    self.open = true
    self.visible = true
    sfx(self.sound)
  end
end

function CollectAllGoal:draw()
  if self.showCounter and not self.open and self.left then
    text(self.itemTag .. "s left: " .. self.left, 4, 4, 7)
  end
end

-- onEnter runs automatically when another object enters this trigger zone.
function CollectAllGoal:onEnter(other)
  if self.open and isPlayer(other) and self.nextScene ~= "" then
    go(self.nextScene)
  end
end

return CollectAllGoal
