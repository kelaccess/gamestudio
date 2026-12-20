-- @name Switch Button
-- @category Game logic
-- @about A wall or floor button: press E nearby to toggle a target object (by name) on and off.
-- @needs a target object named targetName (a Locked Door, a light, a platform ...)
--
-- How to use: attach to a small box and set targetName. Every object with that name or tag
-- is toggled. If the target's script has setActive(on) it is called (doors open);
-- otherwise the target is hidden while on (it still collides: use a door for barriers).

local Switch = {}

-- settings (change these)
Switch.targetName = "door"
Switch.useDistance = 2.5
Switch.onColor = 0x40ff60
Switch.offColor = 0xff4040

local function setTargets(targetName, isOn)
  for _, target in ipairs(findAll(targetName)) do
    if type(target.setActive) == "function" then target:setActive(isOn) else target.visible = not isOn end
  end
end

function Switch:init()
  self.on = false
  self.color = self.offColor
  self.press = 0
end

function Switch:toggle()
  self.on = not self.on
  self.color = self.on and self.onColor or self.offColor
  self.press = 0.2
  synth("blip") -- plays a built-in sound effect
  setTargets(self.targetName, self.on)
end

-- dt (delta time) is the seconds since the last frame.
function Switch:update(dt)
  local player = findAll("player")[1]
  self.near = player ~= nil and self:dist(player) < self.useDistance
  -- keyp/btnp are true only on the frame the key or button is first pressed.
  if self.near and (keyp("e") or btnp("x")) then self:toggle() end
  -- Glow brightly for a moment after a press.
  self.press = math.max(self.press - dt, 0)
  self.emissive = self.press > 0 and 0.8 or 0.2
end

function Switch:draw()
  if not self.near then return end
  local posX, posY, posZ = self:worldPos()
  -- worldToScreen converts a 3D world point into 2D screen coordinates (nil if off-screen).
  local screenX, screenY = worldToScreen(posX, posY + 0.8, posZ)
  if screenX then text("E: switch", screenX, screenY, 7, nil, "center") end
end

return Switch
