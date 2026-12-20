-- @name Locked Door
-- @category Game logic
-- @about A solid door that slides up when the player comes close holding the right key.
-- @needs a Key with the same keyName (or set needsKey = false and open it with a switch)
--
-- How to use: attach to a tall box. Switches, levers and pressure plates can also
-- open and close it: they call door:setActive(true / false).

local Door = {}

-- settings (change these)
Door.keyName = "gold"    -- which key opens it
Door.needsKey = true     -- false = only switches/levers/plates open it
Door.openDistance = 3    -- how close the player must be
Door.slideSpeed = 3      -- units per second
Door.useUpKey = false    -- true = the key is used up when the door opens

function Door:init()
  -- keys is a global table shared with Key scripts.
  keys = keys or {}
  self.closedY = self.y
  self.openY = self.y + self.sy + 0.1
  self.open = false
  self:body("static") -- solid barrier that does not fall with gravity
end

function Door:setActive(isOpen)
  if isOpen ~= self.open then synth("blip") end -- plays a built-in sound effect
  self.open = isOpen
end

function Door:hasKey()
  return (keys and keys[self.keyName]) or false
end

-- dt (delta time) is the seconds since the last frame.
function Door:update(dt)
  local player = findAll("player")[1]
  self.near = player ~= nil and self:dist(player) < self.openDistance + self.sx * 0.5
  if self.needsKey and not self.open and self.near and self:hasKey() then
    if self.useUpKey then keys[self.keyName] = nil end
    self:setActive(true)
  end
  local targetY = self.open and self.openY or self.closedY
  -- approach moves self.y toward targetY by at most slideSpeed * dt this frame.
  if self.y ~= targetY then self.y = approach(self.y, targetY, self.slideSpeed * dt) end
end

function Door:draw()
  if not (self.needsKey and self.near and not self.open) then return end
  -- worldToScreen converts a 3D world point into 2D screen coordinates (nil if off-screen).
  local screenX, screenY = worldToScreen(self:worldPos())
  if screenX then text("Needs the " .. self.keyName .. " key", screenX, screenY, 8, nil, "center") end
end

return Door
