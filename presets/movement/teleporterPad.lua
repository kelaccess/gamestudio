-- @name Teleporter pad
-- @category Movement
-- @about Instantly sends whatever steps on it to another object (for example a second pad).
-- @needs a trigger zone (static body with "sensor" ticked), and a destination object
--
-- How to use: attach to a trigger zone. Type the destination object's name
-- in `destination`. Two pads that point at each other make a two-way portal;
-- a short cooldown stops things from bouncing straight back.

local TeleporterPad = {}

-- settings (change these)
TeleporterPad.destination = "pad2"  -- name of the object to teleport to
TeleporterPad.onlyTag = ""          -- e.g. "player" to only teleport the player ("" = anything)
TeleporterPad.heightAbove = 1       -- arrive this high above the destination
TeleporterPad.cooldown = 1          -- seconds before the traveller can teleport again
TeleporterPad.keepSpeed = false     -- false = stop the traveller on arrival

function TeleporterPad:onEnter(other)
  if self.onlyTag ~= "" and other.tag ~= self.onlyTag then return end
  -- time() returns total elapsed play time in seconds
  if (other.teleportReady or 0) > time() then return end

  local goal = find(self.destination)
  if not goal or goal == self then return end

  local goalX, goalY, goalZ = goal:worldPos()
  other:setPos(goalX, goalY + self.heightAbove, goalZ)
  if not self.keepSpeed then other:setVel(0, 0, 0) end
  other.teleportReady = time() + self.cooldown
  synth("powerup")
end

return TeleporterPad
