-- @name Checkpoint
-- @category Game logic
-- @about Touching it saves the player's respawn point (global respawnPoint) and lights it up.
-- @needs nothing; a Kill Zone sends the player back here
--
-- How to use: attach to a flag, a pad or an invisible trigger zone.

local Checkpoint = {}

-- settings (change these)
Checkpoint.activeColor = 0x40ff60
Checkpoint.height = 1.5   -- respawn this far above the checkpoint

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function Checkpoint:init()
  -- Make this a trigger zone so the player walks through it instead of bumping into it.
  self:body("static", { sensor = true })
end

-- onEnter runs automatically when another object enters this trigger zone.
function Checkpoint:onEnter(player)
  if not isPlayer(player) then return end
  local posX, posY, posZ = self:worldPos()
  -- respawnPoint is a global table shared with Kill Zone and Health scripts.
  local previous = respawnPoint
  respawnPoint = { x = posX, y = posY + self.height, z = posZ, owner = self, scene = scene() }
  if previous and previous.owner == self then return end -- already our checkpoint
  -- Dim the previous checkpoint so only the active one glows.
  if previous and previous.owner and previous.owner.alive and previous.owner.oldColor then
    previous.owner.color = previous.owner.oldColor
    previous.owner.emissive = 0
  end
  self.oldColor = self.color
  self.color = self.activeColor
  self.emissive = 0.5
  synth("powerup") -- plays a built-in sound effect
end

return Checkpoint
