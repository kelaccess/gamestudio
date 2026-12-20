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

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

function Checkpoint:init()
  self:body("static", { sensor = true })
end

function Checkpoint:onEnter(p)
  if not isPlayer(p) then return end
  local x, y, z = self:worldPos()
  local old = respawnPoint
  respawnPoint = { x = x, y = y + self.height, z = z, owner = self, scene = scene() }
  if old and old.owner == self then return end -- already ours
  -- dim the previous checkpoint
  if old and old.owner and old.owner.alive and old.owner.oldColor then
    old.owner.color = old.owner.oldColor
    old.owner.emissive = 0
  end
  self.oldColor = self.color
  self.color = self.activeColor
  self.emissive = 0.5
  synth("powerup")
end

return Checkpoint
