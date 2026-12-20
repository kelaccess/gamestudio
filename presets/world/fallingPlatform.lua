-- @name Falling platform
-- @category World
-- @about Shakes when you step on it, drops a moment later, then comes back.
-- @needs nothing (it gives itself a kinematic body)
--
-- How to use: attach to a flat box over a pit. Anything with a body that
-- lands on top sets it off (set onlyFor to "player" to ignore crates).

local FallingPlatform = {}

-- settings (change these)
FallingPlatform.delay = 0.6        -- seconds of shaking before it drops
FallingPlatform.fallSpeed = 25     -- how fast it accelerates down
FallingPlatform.fallDistance = 30  -- how far it falls before vanishing
FallingPlatform.respawnTime = 3    -- seconds until it is back
FallingPlatform.onlyFor = ""       -- name or tag that triggers it ("" = anything)

function FallingPlatform:init()
  self:body("kinematic")
  self.homeX, self.homeY, self.homeZ = self.x, self.y, self.z
  self.state, self.timer, self.dropSpeed = "idle", 0, 0
end

function FallingPlatform:somethingOnTop()
  for _, other in ipairs(self:touching()) do
    local _, otherY = other:worldPos()
    local matchesFilter = self.onlyFor == "" or other.name == self.onlyFor or other.tag == self.onlyFor
    if matchesFilter and otherY > self.y then return true end
  end
  return false
end

function FallingPlatform:update(dt)
  -- dt is the seconds since the last frame
  self.timer = self.timer + dt
  if self.state == "idle" then
    if self:somethingOnTop() then
      self.state, self.timer = "shaking", 0
      synth("step")
    end
  elseif self.state == "shaking" then
    self.x = self.homeX + (rnd(0.1) - 0.05)
    self.z = self.homeZ + (rnd(0.1) - 0.05)
    if self.timer >= self.delay then
      self.state, self.timer, self.dropSpeed = "falling", 0, 0
      self.x, self.z = self.homeX, self.homeZ
    end
  elseif self.state == "falling" then
    self.dropSpeed = self.dropSpeed + self.fallSpeed * dt
    self.y = self.y - self.dropSpeed * dt
    if self.homeY - self.y > self.fallDistance then
      self.state, self.timer = "gone", 0
      self.visible = false
    end
  elseif self.state == "gone" and self.timer >= self.respawnTime then
    self:setPos(self.homeX, self.homeY, self.homeZ)
    self.visible = true
    self.state = "idle"
  end
end

return FallingPlatform
