-- @name Scene Portal
-- @category Game logic
-- @about A glowing doorway: when the player walks in, it switches to another scene with go().
-- @needs a scene called sceneName (made in the editor's Scene box)
--
-- How to use: attach to a box or ring and set sceneName. Shows a warning if the scene is missing.

local Portal = {}

-- settings (change these)
Portal.sceneName = "level2"
Portal.pulseSpeed = 3

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

local function sceneExists(name)
  for _, s in ipairs(scenes()) do
    if s == name then return true end
  end
  return false
end

function Portal:init()
  self.t = 0
  self:body("static", { sensor = true })
end

function Portal:update(dt)
  self.t = self.t + dt
  self.emissive = 0.5 + math.sin(self.t * self.pulseSpeed) * 0.3
end

function Portal:onEnter(p)
  if self.used or not isPlayer(p) then return end
  if not sceneExists(self.sceneName) then
    warn("Portal: there is no scene called '" .. self.sceneName .. "'")
    return
  end
  self.used = true
  synth("powerup")
  go(self.sceneName)
end

return Portal
