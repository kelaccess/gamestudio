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
  keys = keys or {}
  self.closedY = self.y
  self.openY = self.y + self.sy + 0.1
  self.open = false
  self:body("static")
end

function Door:setActive(on)
  if on ~= self.open then synth("blip") end
  self.open = on
end

function Door:hasKey()
  return (keys and keys[self.keyName]) or false
end

function Door:update(dt)
  local p = findAll("player")[1]
  self.near = p ~= nil and self:dist(p) < self.openDistance + self.sx * 0.5
  if self.needsKey and not self.open and self.near and self:hasKey() then
    if self.useUpKey then keys[self.keyName] = nil end
    self:setActive(true)
  end
  local goal = self.open and self.openY or self.closedY
  if self.y ~= goal then self.y = approach(self.y, goal, self.slideSpeed * dt) end
end

function Door:draw()
  if not (self.needsKey and self.near and not self.open) then return end
  local sx, sy = worldToScreen(self:worldPos())
  if sx then text("Needs the " .. self.keyName .. " key", sx, sy, 8, nil, "center") end
end

return Door
