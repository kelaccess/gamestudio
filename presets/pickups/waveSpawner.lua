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
  score = score or 0
  self.wave = 0
  self.enemies = {}
end

function Waves:startWave()
  self.wave = self.wave + 1
  local count = self.firstWave + (self.wave - 1) * self.extraPerWave
  local cx, cy, cz = self:worldPos()
  local template = self.templateName ~= "" and find(self.templateName) or nil
  for i = 1, count do
    local a = i / count * math.pi * 2
    local x, z = cx + math.cos(a) * self.radius, cz + math.sin(a) * self.radius
    local e
    if template then
      -- move the template, copy it, put it back (the copy's init sees the right spot)
      local tx, ty, tz = template:pos()
      template:setPos(x, cy + 1, z)
      e = template:clone()
      template:setPos(tx, ty, tz)
      e.visible = true
    else
      e = spawn("sphere", { x = x, y = cy + 1, z = z, color = 8, body = "dynamic", tag = "enemy" })
    end
    table.insert(self.enemies, e)
  end
  synth("laser")
end

function Waves:update(dt)
  for i = #self.enemies, 1, -1 do
    if not self.enemies[i].alive then table.remove(self.enemies, i) end
  end
  if #self.enemies > 0 or self.finished then return end
  -- everyone is gone: reward, then count down to the next wave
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
  local w, h = screen()
  local msg
  if self.finished then
    msg = "All waves cleared!"
  elseif #self.enemies == 0 then
    msg = "Wave " .. (self.wave + 1) .. " in " .. math.ceil(self.timer or self.pause)
  else
    msg = "Wave " .. self.wave .. "  enemies: " .. #self.enemies
  end
  text(msg, w / 2, h - 20, 7, nil, "center")
end

return Waves
