-- @name Kill Zone
-- @category Game logic
-- @about Anything the player falls into (lava, pit, water): back to the last checkpoint, minus a life.
-- @needs nothing; uses the global respawnPoint from a Checkpoint, or the player's start
--
-- How to use: attach to a big flat box below the level or over lava.
-- If the global lives exists it goes down by 1 (a Lives Counter handles game over).

local KillZone = {}

-- settings (change these)
KillZone.hideInGame = true     -- make the box invisible while playing
KillZone.destroyOthers = false -- also delete other physics objects that fall in
KillZone.sound = "lose"

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function KillZone:init()
  if self.hideInGame then self.visible = false end
  -- Make this a trigger zone so objects pass inside instead of landing on top.
  self:body("static", { sensor = true })
  -- Remember where the player started, in case no checkpoint was touched yet.
  -- respawnPoint is a global table shared with Checkpoint and Health scripts.
  local player = findAll("player")[1]
  local fromOtherScene = respawnPoint and respawnPoint.scene ~= scene()
  if player and (not respawnPoint or fromOtherScene) then
    local startX, startY, startZ = player:worldPos()
    respawnPoint = { x = startX, y = startY, z = startZ, scene = scene() }
  end
end

-- onEnter runs automatically when another object enters this trigger zone.
function KillZone:onEnter(other)
  if not isPlayer(other) then
    -- Only destroy objects whose center is inside the box (so the floor it rests on is safe).
    local otherX, otherY, otherZ = other:worldPos()
    local zoneX, zoneY, zoneZ = self:worldPos()
    local isInside = math.abs(otherX - zoneX) < self.sx / 2
      and math.abs(otherY - zoneY) < self.sy / 2
      and math.abs(otherZ - zoneZ) < self.sz / 2
    if self.destroyOthers and isInside then other:destroy() end
    return
  end
  local savedSpot = respawnPoint or { x = 0, y = 2, z = 0 }
  other:setPos(savedSpot.x, savedSpot.y, savedSpot.z)
  other:setVel(0, 0, 0)
  -- lives is a global number shared with Lives Counter.
  if lives then lives = lives - 1 end
  if other.maxHealth then other.health = other.maxHealth end
  synth(self.sound) -- plays a built-in sound effect
end

return KillZone
