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

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

function Key:init()
  keys = keys or {}
  self.baseY = self.y
  self.t = 0
  self.emissive = 0.4
  self:body("static", { sensor = true })
end

function Key:update(dt)
  self.t = self.t + dt
  self.ry = self.ry + self.spinSpeed * dt
  self.y = self.baseY + math.sin(self.t * 2) * 0.2
end

function Key:onEnter(p)
  if self.taken or not isPlayer(p) then return end
  self.taken = true
  keys = keys or {}
  keys[self.keyName] = true
  p.hasKey = true
  synth("powerup")
  self:destroy()
end

return Key
