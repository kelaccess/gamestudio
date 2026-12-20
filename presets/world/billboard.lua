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
  local camX, camY, camZ = cam.pos()
  if self.uprightOnly then
    local posX, _, posZ = self:worldPos()
    local offsetX, offsetZ = camX - posX, camZ - posZ
    -- Skip turning when right on top of the camera to avoid jitter
    if offsetX * offsetX + offsetZ * offsetZ > 0.0001 then
      -- Convert the direction to the camera into a Y rotation angle (front faces -Z)
      self.ry = math.deg(math.atan(-offsetX, -offsetZ))
    end
  else
    self:lookAt(camX, camY, camZ)
  end
end

return Billboard
