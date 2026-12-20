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

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

function KillZone:init()
  if self.hideInGame then self.visible = false end
  self:body("static", { sensor = true })
  -- remember where the player started, in case no checkpoint was touched yet
  local p = findAll("player")[1]
  local fromOtherScene = respawnPoint and respawnPoint.scene ~= scene()
  if p and (not respawnPoint or fromOtherScene) then
    local x, y, z = p:worldPos()
    respawnPoint = { x = x, y = y, z = z, scene = scene() }
  end
end

function KillZone:onEnter(other)
  if not isPlayer(other) then
    -- only things whose centre is inside the box (so the floor it rests on is safe)
    local x, y, z = other:worldPos()
    local zx, zy, zz = self:worldPos()
    local inside = math.abs(x - zx) < self.sx / 2 and math.abs(y - zy) < self.sy / 2 and math.abs(z - zz) < self.sz / 2
    if self.destroyOthers and inside then other:destroy() end
    return
  end
  local r = respawnPoint or { x = 0, y = 2, z = 0 }
  other:setPos(r.x, r.y, r.z)
  other:setVel(0, 0, 0)
  if lives then lives = lives - 1 end
  if other.maxHealth then other.health = other.maxHealth end
  synth(self.sound)
end

return KillZone
