-- @name Magnet
-- @category Pickups
-- @about Timed power-up: for a few seconds, coins and gems fly toward the player.
-- @needs coins tagged "coin" (the Coin and Gem presets tag themselves)
--
-- How to use: attach to a small object. Change pullTag if your coins use another tag.

local Magnet = {}

-- settings (change these)
Magnet.duration = 10     -- seconds
Magnet.radius = 12       -- how far away coins get pulled from
Magnet.pullSpeed = 10    -- units per second
Magnet.pullTag = "coin"

local function isPlayer(other)
  return other ~= nil and (other.name == "player" or other.tag == "player")
end

function Magnet:init()
  -- Make this a trigger zone so the player walks through it instead of bouncing off.
  self:body("static", { sensor = true })
end

-- onEnter runs automatically when another object enters this trigger zone.
function Magnet:onEnter(player)
  if self.player or not isPlayer(player) then return end
  self.player = player
  self.timeLeft = self.duration
  self.visible = false
  synth("powerup") -- plays a built-in sound effect
end

-- dt (delta time) is the seconds since the last frame.
function Magnet:update(dt)
  local player = self.player
  if not player then
    self.ry = self.ry + 90 * dt
    return
  end
  self.timeLeft = self.timeLeft - dt
  if self.timeLeft <= 0 or not player.alive then
    self:destroy()
    return
  end
  local playerX, playerY, playerZ = player:worldPos()
  for _, coin in ipairs(findAll(self.pullTag)) do
    local distance = coin:dist(playerX, playerY, playerZ)
    if distance < self.radius and distance > 0.01 then
      local step = math.min(self.pullSpeed * dt / distance, 1)
      coin.x = coin.x + (playerX - coin.x) * step
      coin.z = coin.z + (playerZ - coin.z) * step
      -- Coins bob around baseY, so move baseY instead of y when it exists.
      if coin.baseY then coin.baseY = coin.baseY + (playerY - coin.baseY) * step else coin.y = coin.y + (playerY - coin.y) * step end
    end
  end
end

function Magnet:draw()
  if not self.player then return end
  local screenWidth = screen()
  text("MAGNET", screenWidth - 70, 66, 8)
  bar(screenWidth - 70, 78, 60, 5, self.timeLeft / self.duration, 8, 1)
end

return Magnet
