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

local function setTargets(name, on)
  for _, t in ipairs(findAll(name)) do
    if type(t.setActive) == "function" then t:setActive(on) else t.visible = not on end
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
  synth("blip")
  setTargets(self.targetName, self.on)
end

function Switch:update(dt)
  local p = findAll("player")[1]
  self.near = p ~= nil and self:dist(p) < self.useDistance
  if self.near and (keyp("e") or btnp("x")) then self:toggle() end
  -- glow brightly for a moment after a press
  self.press = math.max(self.press - dt, 0)
  self.emissive = self.press > 0 and 0.8 or 0.2
end

function Switch:draw()
  if not self.near then return end
  local x, y, z = self:worldPos()
  local sx, sy = worldToScreen(x, y + 0.8, z)
  if sx then text("E: switch", sx, sy, 7, nil, "center") end
end

return Switch
