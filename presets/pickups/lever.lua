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

local function setTargets(name, on)
  for _, t in ipairs(findAll(name)) do
    if type(t.setActive) == "function" then t:setActive(on) else t.visible = not on end
  end
end

function Lever:init()
  self.on = false
  self.angle = -35
  -- pivot at the top of the base, handle sticking up from it
  -- (the pivot undoes the base's scale so the handle keeps its size on any base)
  self.pivot = spawn("empty", { parent = self, y = 0.5, scale = { 1 / self.sx, 1 / self.sy, 1 / self.sz } })
  spawn("cylinder", { parent = self.pivot, y = 0.6, sx = 0.15, sy = 1.2, sz = 0.15, color = self.handleColor })
  spawn("sphere", { parent = self.pivot, y = 1.25, scale = 0.35, color = 8 })
  self.pivot.rz = -self.angle
end

function Lever:update(dt)
  local p = findAll("player")[1]
  self.near = p ~= nil and self:dist(p) < self.useDistance and not (self.oneWay and self.on)
  if self.near and (keyp("e") or btnp("x")) then
    self.on = not self.on
    synth("blip")
    setTargets(self.targetName, self.on)
  end
  -- swing the handle smoothly toward its new side
  local goal = self.on and 35 or -35
  self.angle = approach(self.angle, goal, 300 * dt)
  if self.pivot.alive then self.pivot.rz = -self.angle end
end

function Lever:draw()
  if not self.near then return end
  local x, y, z = self:worldPos()
  local sx, sy = worldToScreen(x, y + 1.8, z)
  if sx then text("E: pull", sx, sy, 7, nil, "center") end
end

return Lever
