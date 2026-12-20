-- @name Ghost
-- @category Enemies
-- @about Floats straight through walls toward the player, but freezes and fades while you look at it.
-- @needs no body (that is how it passes through walls)
--
-- How to use: attach to a see-through sphere or model. After it touches the
-- player it vanishes and creeps back from somewhere else. Change the settings below.

local Ghost = {}

-- settings (change these)
Ghost.speed = 1.5
Ghost.shy = true          -- stops moving while the camera looks at it
Ghost.shyAngle = 35       -- "looking at it" means within this many degrees of the view centre
Ghost.hoverHeight = 1.2   -- reappears this high above the player's centre
Ghost.respawnTime = 2
Ghost.respawnDistance = 8
Ghost.power = 1
Ghost.health = 2

local function findPlayer()
  return find("player") or findAll("player")[1]
end

local function hurt(target, amount, from)
  if not target or not target.alive then return end
  if target.damage then
    target:damage(amount, from)
  elseif target == findPlayer() then
    target.health = (target.health or 3) - amount
  end
end

local function watched(self)
  local cx, cy, cz = cam.pos()
  local fx, fy, fz = cam.forward()
  local x, y, z = self:worldPos()
  local dx, dy, dz = x - cx, y - cy, z - cz
  local d = math.max(math.sqrt(dx * dx + dy * dy + dz * dz), 0.01)
  return (dx * fx + dy * fy + dz * fz) / d > math.cos(math.rad(self.shyAngle))
end

function Ghost:init()
  self.t = rnd(6)
  self.hidden = 0
  self.alpha = 0.6
end

function Ghost:update(dt)
  self.t = self.t + dt
  local p = findPlayer()
  if not p then return end
  local px, py, pz = p:worldPos()

  if self.hidden > 0 then                    -- gone for a while, then pops up elsewhere
    self.hidden = self.hidden - dt
    if self.hidden <= 0 then
      local a = rnd(math.pi * 2)
      self:setPos(px + math.cos(a) * self.respawnDistance, py + self.hoverHeight, pz + math.sin(a) * self.respawnDistance)
      self.visible = true
    end
    return
  end

  local shy = self.shy and watched(self)
  self.alpha = approach(self.alpha, shy and 0.2 or 0.6, dt * 2)
  if not shy then
    local x, y, z = self:worldPos()
    local dx, dy, dz = px - x, py + 0.3 - y, pz - z
    local d = math.max(math.sqrt(dx * dx + dy * dy + dz * dz), 0.01)
    local step = self.speed * dt
    self:move(dx / d * step, dy / d * step + math.sin(self.t * 3) * 0.3 * dt, dz / d * step)
    self:lookAt(px, y, pz)
  end

  if self:dist(p) < 1 then
    hurt(p, self.power, self)
    synth{ wave = "sine", freq = 600, slide = -900, dur = 0.4, vol = 0.3, vibrato = 8 }
    self.visible = false
    self.hidden = self.respawnTime
  end
end

function Ghost:damage(amount, from)
  if self.hidden > 0 then return end
  self.health = self.health - amount
  if self.health <= 0 then
    synth("lose")
    self:destroy()
  end
end

return Ghost
