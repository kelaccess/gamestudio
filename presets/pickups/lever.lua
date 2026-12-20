-- @name Lever
-- @category Game logic
-- @about A lever with a handle that flips left or right when the player presses E nearby.
-- @needs a target object named targetName (optional: it still flips without one)
--
-- How to use: attach to a small base box; the lever builds its own handle.
-- Flipped right = on. Targets with setActive(on) get called (a Locked Door opens);
-- any other target is hidden while on (it still collides: use a door for barriers).

local Lever = {}

-- settings (change these)
Lever.targetName = "door"
Lever.useDistance = 2.5
Lever.handleColor = 0xd0d0d0
Lever.oneWay = false   -- true = can only be pulled once

local function setTargets(targetName, isOn)
  for _, target in ipairs(findAll(targetName)) do
    if type(target.setActive) == "function" then target:setActive(isOn) else target.visible = not isOn end
  end
end

function Lever:init()
  self.on = false
  self.angle = -35
  -- Pivot at the top of the base, with the handle sticking up from it.
  -- The pivot undoes the base's scale so the handle keeps its size on any base.
  self.pivot = spawn("empty", { parent = self, y = 0.5, scale = { 1 / self.sx, 1 / self.sy, 1 / self.sz } })
  spawn("cylinder", { parent = self.pivot, y = 0.6, sx = 0.15, sy = 1.2, sz = 0.15, color = self.handleColor })
  spawn("sphere", { parent = self.pivot, y = 1.25, scale = 0.35, color = 8 })
  self.pivot.rz = -self.angle
end

-- dt (delta time) is the seconds since the last frame.
function Lever:update(dt)
  local player = findAll("player")[1]
  self.near = player ~= nil and self:dist(player) < self.useDistance and not (self.oneWay and self.on)
  -- keyp/btnp are true only on the frame the key or button is first pressed.
  if self.near and (keyp("e") or btnp("x")) then
    self.on = not self.on
    synth("blip") -- plays a built-in sound effect
    setTargets(self.targetName, self.on)
  end
  -- Swing the handle smoothly toward its new side using approach(current, target, step).
  local targetAngle = self.on and 35 or -35
  self.angle = approach(self.angle, targetAngle, 300 * dt)
  if self.pivot.alive then self.pivot.rz = -self.angle end
end

function Lever:draw()
  if not self.near then return end
  local posX, posY, posZ = self:worldPos()
  -- worldToScreen converts a 3D world point into 2D screen coordinates (nil if off-screen).
  local screenX, screenY = worldToScreen(posX, posY + 1.8, posZ)
  if screenX then text("E: pull", screenX, screenY, 7, nil, "center") end
end

return Lever
