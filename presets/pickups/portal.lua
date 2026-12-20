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

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

local function sceneExists(targetName)
  for _, sceneName in ipairs(scenes()) do
    if sceneName == targetName then return true end
  end
  return false
end

function Portal:init()
  self.t = 0
  -- Make this a trigger zone so the player walks inside instead of bouncing off.
  self:body("static", { sensor = true })
end

-- dt (delta time) is the seconds since the last frame.
function Portal:update(dt)
  self.t = self.t + dt
  self.emissive = 0.5 + math.sin(self.t * self.pulseSpeed) * 0.3
end

-- onEnter runs automatically when another object enters this trigger zone.
function Portal:onEnter(player)
  if self.used or not isPlayer(player) then return end
  if not sceneExists(self.sceneName) then
    warn("Portal: there is no scene called '" .. self.sceneName .. "'")
    return
  end
  self.used = true
  synth("powerup") -- plays a built-in sound effect
  go(self.sceneName) -- loads the target scene by name
end

return Portal
