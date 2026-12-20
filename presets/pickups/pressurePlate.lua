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

local function setTargets(name, on)
  for _, t in ipairs(findAll(name)) do
    if type(t.setActive) == "function" then t:setActive(on) else t.visible = not on end
  end
end

function Plate:init()
  self.onTop = {}        -- things standing on it, by id
  self.baseY = self.y
  self.offColor = self.color
  self:body("static", { sensor = true })
end

function Plate:setPressed(on)
  if on == self.pressed then return end
  self.pressed = on
  self.color = on and self.onColor or self.offColor
  self.y = on and self.baseY - self.sinkDepth or self.baseY
  synth("blip", { freq = on and "C5" or "G4" })
  setTargets(self.targetName, on)
end

function Plate:onEnter(other)
  -- only count things above the plate (not the floor it lies on)
  local _, y = other:worldPos()
  local _, py = self:worldPos()
  if y > py then self.onTop[other.id] = other end
end

function Plate:onExit(other)
  self.onTop[other.id] = nil
end

function Plate:update(dt)
  local any = false
  for id, o in pairs(self.onTop) do
    if o.alive then any = true else self.onTop[id] = nil end
  end
  self:setPressed(any)
end

return Plate
