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

local function isPlayer(o)
  return o ~= nil and (o.name == "player" or o.tag == "player")
end

function Magnet:init()
  self:body("static", { sensor = true })
end

function Magnet:onEnter(p)
  if self.player or not isPlayer(p) then return end
  self.player = p
  self.timeLeft = self.duration
  self.visible = false
  synth("powerup")
end

function Magnet:update(dt)
  local p = self.player
  if not p then
    self.ry = self.ry + 90 * dt
    return
  end
  self.timeLeft = self.timeLeft - dt
  if self.timeLeft <= 0 or not p.alive then
    self:destroy()
    return
  end
  local px, py, pz = p:worldPos()
  for _, c in ipairs(findAll(self.pullTag)) do
    local d = c:dist(px, py, pz)
    if d < self.radius and d > 0.01 then
      local step = math.min(self.pullSpeed * dt / d, 1)
      c.x = c.x + (px - c.x) * step
      c.z = c.z + (pz - c.z) * step
      -- coins bob around baseY, so move that instead of y when it exists
      if c.baseY then c.baseY = c.baseY + (py - c.baseY) * step else c.y = c.y + (py - c.y) * step end
    end
  end
end

function Magnet:draw()
  if not self.player then return end
  local w = screen()
  text("MAGNET", w - 70, 66, 8)
  bar(w - 70, 78, 60, 5, self.timeLeft / self.duration, 8, 1)
end

return Magnet
