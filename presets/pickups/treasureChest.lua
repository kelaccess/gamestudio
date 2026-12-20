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
  -- score is a global number shared across all scripts.
  score = score or 0
  self:body("static") -- solid box that does not fall with gravity
  -- The lid swings on a hinge (an empty object) at the back top edge.
  self.hinge = spawn("empty", { parent = self, y = 0.5, z = 0.5 })
  spawn("cube", { parent = self.hinge, y = 0.1, z = -0.5, sy = 0.2, color = self.lidColor })
  self.lidAngle = 0
  self.opened = false
end

-- dt (delta time) is the seconds since the last frame.
function Chest:update(dt)
  local player = findAll("player")[1]
  self.near = player ~= nil and not self.opened and self:dist(player) < self.openDistance
  -- keyp/btnp are true only on the frame the key or button is first pressed.
  if self.near and (keyp("e") or btnp("x")) then
    self.opened = true
    score = (score or 0) + self.value
    synth("powerup") -- plays a built-in sound effect
  end
  if self.opened and self.lidAngle < 110 then
    self.lidAngle = math.min(self.lidAngle + 200 * dt, 110)
    if self.hinge.alive then self.hinge.rx = self.lidAngle end
  end
end

function Chest:draw()
  if not self.near then return end
  local posX, posY, posZ = self:worldPos()
  -- worldToScreen converts a 3D world point into 2D screen coordinates (nil if off-screen).
  local screenX, screenY = worldToScreen(posX, posY + 1, posZ)
  if screenX then text("Press E", screenX, screenY, 7, nil, "center") end
end

return Chest
