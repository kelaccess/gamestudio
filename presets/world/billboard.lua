-- @name Billboard
-- @category Effects
-- @about Always turns to face the camera, like a sign, sprite or name tag.
-- @needs nothing
--
-- How to use: attach to a thin box (or a model) whose front faces -Z.
-- With uprightOnly it only turns left and right, so it never tips over.

local Billboard = {}

-- settings (change these)
Billboard.uprightOnly = true   -- false = also tilts up and down toward the camera

function Billboard:update(dt)
  local cx, cy, cz = cam.pos()
  if self.uprightOnly then
    local x, _, z = self:worldPos()
    local dx, dz = cx - x, cz - z
    if dx * dx + dz * dz > 0.0001 then
      self.ry = math.deg(math.atan(-dx, -dz))
    end
  else
    self:lookAt(cx, cy, cz)
  end
end

return Billboard
