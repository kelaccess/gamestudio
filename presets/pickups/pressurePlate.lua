-- @name Pressure Plate
-- @category Game logic
-- @about A floor plate that is pressed while anything stands on it, and activates a target.
-- @needs a target object named targetName (optional)
--
-- How to use: attach to a flat box lying on the ground (e.g. 2 x 0.4 x 2).
-- Players, crates and other physics objects all press it. Targets with setActive(on)
-- get called (a Locked Door opens while pressed); others are hidden while pressed.

local Plate = {}

-- settings (change these)
Plate.targetName = "door"
Plate.onColor = 0x40ff60
Plate.sinkDepth = 0.1

local function setTargets(targetName, isOn)
  for _, target in ipairs(findAll(targetName)) do
    if type(target.setActive) == "function" then target:setActive(isOn) else target.visible = not isOn end
  end
end

function Plate:init()
  self.onTop = {}        -- things standing on it, by id
  self.baseY = self.y
  self.offColor = self.color
  -- Make this a trigger zone so objects pass slightly into it and trigger onEnter/onExit.
  self:body("static", { sensor = true })
end

function Plate:setPressed(isPressed)
  if isPressed == self.pressed then return end
  self.pressed = isPressed
  self.color = isPressed and self.onColor or self.offColor
  self.y = isPressed and self.baseY - self.sinkDepth or self.baseY
  synth("blip", { freq = isPressed and "C5" or "G4" }) -- plays a built-in sound effect
  setTargets(self.targetName, isPressed)
end

-- onEnter runs automatically when another object enters this trigger zone.
function Plate:onEnter(other)
  -- Only count things above the plate (not the floor it lies on).
  local _, otherY = other:worldPos()
  local _, plateY = self:worldPos()
  if otherY > plateY then self.onTop[other.id] = other end
end

-- onExit runs automatically when an object leaves this trigger zone.
function Plate:onExit(other)
  self.onTop[other.id] = nil
end

-- dt (delta time) is the seconds since the last frame.
function Plate:update(dt)
  local hasWeight = false
  for id, object in pairs(self.onTop) do
    if object.alive then hasWeight = true else self.onTop[id] = nil end
  end
  self:setPressed(hasWeight)
end

return Plate
