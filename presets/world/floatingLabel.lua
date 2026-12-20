-- @name Floating Label
-- @category World
-- @about [Beta, untested] Draws a text label that floats above this object on screen.
-- @needs nothing
--
-- How to use: attach to any object (a sign, an NPC, a shop) and set the text.
-- The label hides when the object is behind the camera or too far away.

local FloatingLabel = {}

-- settings (change these)
FloatingLabel.text = "Hello!"
FloatingLabel.height = 1.2    -- how far above the object's centre
FloatingLabel.color = 7       -- palette number or "#rrggbb"
FloatingLabel.maxDistance = 20 -- hide when the camera is farther than this

function FloatingLabel:draw()
  local x, y, z = self:worldPos()
  local camX, camY, camZ = cam.pos()
  local dx, dy, dz = x - camX, y - camY, z - camZ
  if dx * dx + dy * dy + dz * dz > self.maxDistance * self.maxDistance then return end
  -- worldToScreen turns a 3D position into screen pixels (nil when behind the camera)
  local sx, sy = worldToScreen(x, y + self.height, z)
  if sx then
    text(self.text, sx, sy, self.color, nil, "center")
  end
end

return FloatingLabel
