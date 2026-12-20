-- @name Key
-- @category Pickups
-- @about A floating key. Picking it up sets keys[keyName] = true and player.hasKey = true.
-- @needs nothing; pair it with a Locked Door that uses the same keyName
--
-- How to use: attach to a small object and give it a keyName ("gold", "red" ...).

local Key = {}

-- settings (change these)
Key.keyName = "gold"
Key.spinSpeed = 120

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function Key:init()
  -- keys is a global table shared with Locked Door scripts.
  keys = keys or {}
  self.baseY = self.y
  self.t = 0
  self.emissive = 0.4
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- dt (delta time) is the seconds since the last frame, keeping movement smooth at any frame rate.
function Key:update(dt)
  self.t = self.t + dt
  self.ry = self.ry + self.spinSpeed * dt
  self.y = self.baseY + math.sin(self.t * 2) * 0.2
end

-- onEnter runs automatically when another object enters this trigger zone.
function Key:onEnter(player)
  if self.taken or not isPlayer(player) then return end
  self.taken = true
  keys = keys or {}
  keys[self.keyName] = true
  player.hasKey = true
  synth("powerup") -- plays a built-in sound effect
  self:destroy()
end

return Key
