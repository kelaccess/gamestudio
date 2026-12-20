-- @name Wave Spawner
-- @category Game logic
-- @about Sends waves of enemies; the next, bigger wave starts once every enemy is gone.
-- @needs a template object named templateName (optional: plain red balls without one)
--
-- How to use: attach to an object in the middle of the arena. Enemies appear on a
-- ring around it. Each cleared wave gives waveBonus points. Shows "Wave N" on screen.

local Waves = {}

-- settings (change these)
Waves.templateName = ""
Waves.firstWave = 3      -- enemies in wave 1
Waves.extraPerWave = 2   -- how many more each wave
Waves.lastWave = 5       -- 0 = endless
Waves.radius = 8         -- ring size around the spawner
Waves.pause = 3          -- seconds between waves
Waves.waveBonus = 10

function Waves:init()
  -- score is a global number shared across all scripts.
  score = score or 0
  self.wave = 0
  self.enemies = {}
end

function Waves:startWave()
  self.wave = self.wave + 1
  local enemyCount = self.firstWave + (self.wave - 1) * self.extraPerWave
  local centerX, centerY, centerZ = self:worldPos()
  local template = self.templateName ~= "" and find(self.templateName) or nil
  for index = 1, enemyCount do
    local angle = index / enemyCount * math.pi * 2
    local spawnX = centerX + math.cos(angle) * self.radius
    local spawnZ = centerZ + math.sin(angle) * self.radius
    local enemy
    if template then
      -- Move the template, copy it, and put it back so the copy's init sees the right spot.
      local templateX, templateY, templateZ = template:pos()
      template:setPos(spawnX, centerY + 1, spawnZ)
      enemy = template:clone()
      template:setPos(templateX, templateY, templateZ)
      enemy.visible = true
    else
      enemy = spawn("sphere", { x = spawnX, y = centerY + 1, z = spawnZ, color = 8, body = "dynamic", tag = "enemy" })
    end
    table.insert(self.enemies, enemy)
  end
  synth("laser") -- plays a built-in sound effect
end

-- dt (delta time) is the seconds since the last frame.
function Waves:update(dt)
  for index = #self.enemies, 1, -1 do
    if not self.enemies[index].alive then table.remove(self.enemies, index) end
  end
  if #self.enemies > 0 or self.finished then return end
  -- Every enemy is gone: award the bonus, then count down to the next wave.
  if self.wave > 0 and not self.rewarded then
    self.rewarded = true
    score = (score or 0) + self.waveBonus
    if self.lastWave > 0 and self.wave >= self.lastWave then
      self.finished = true
      synth("powerup")
      return
    end
  end
  self.timer = (self.timer or self.pause) - dt
  if self.timer <= 0 then
    self.timer = self.pause
    self.rewarded = false
    self:startWave()
  end
end

function Waves:draw()
  local screenWidth, screenHeight = screen()
  local message
  if self.finished then
    message = "All waves cleared!"
  elseif #self.enemies == 0 then
    message = "Wave " .. (self.wave + 1) .. " in " .. math.ceil(self.timer or self.pause)
  else
    message = "Wave " .. self.wave .. "  enemies: " .. #self.enemies
  end
  text(message, screenWidth / 2, screenHeight - 20, 7, nil, "center")
end

return Waves
