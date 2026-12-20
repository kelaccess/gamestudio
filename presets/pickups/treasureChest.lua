-- @name Treasure Chest
-- @category Pickups
-- @about A chest that opens when the player stands close and presses E, adding to the score.
-- @needs a player object (named or tagged "player")
--
-- How to use: attach to a box (about 1.2 x 0.8 x 0.8). It builds its own lid.
-- The E key is also the gamepad X button.

local Chest = {}

-- settings (change these)
Chest.value = 10         -- points inside
Chest.openDistance = 2.5
Chest.lidColor = 0x8a5a2b

function Chest:init()
  score = score or 0
  self:body("static")
  -- the lid swings on a hinge (an empty) at the back top edge
  self.hinge = spawn("empty", { parent = self, y = 0.5, z = 0.5 })
  spawn("cube", { parent = self.hinge, y = 0.1, z = -0.5, sy = 0.2, color = self.lidColor })
  self.lidAngle = 0
  self.opened = false
end

function Chest:update(dt)
  local p = findAll("player")[1]
  self.near = p ~= nil and not self.opened and self:dist(p) < self.openDistance
  if self.near and (keyp("e") or btnp("x")) then
    self.opened = true
    score = (score or 0) + self.value
    synth("powerup")
  end
  if self.opened and self.lidAngle < 110 then
    self.lidAngle = math.min(self.lidAngle + 200 * dt, 110)
    if self.hinge.alive then self.hinge.rx = self.lidAngle end
  end
end

function Chest:draw()
  if not self.near then return end
  local x, y, z = self:worldPos()
  local sx, sy = worldToScreen(x, y + 1, z)
  if sx then text("Press E", sx, sy, 7, nil, "center") end
end

return Chest
