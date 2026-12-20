-- @name Stompable
-- @category Enemies
-- @about A walker that gets squashed when the player jumps on its head, but hurts from the side.
-- @needs nothing (moves itself; no body or a kinematic body)
--
-- How to use: attach to a small enemy on the floor. It walks back and forth and
-- turns around at walls. The player bounces off when stomping. Change the settings below.

local Stomp = {}

-- settings (change these)
Stomp.speed = 1.5
Stomp.walkDistance = 5    -- turns around after this many metres (or at a wall)
Stomp.bounce = 9          -- upward speed given to the player after a stomp
Stomp.power = 1           -- damage when the player walks into it
Stomp.health = 1          -- stomps needed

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

function Stomp:init()
  self.heading = 1
  self.walked = 0
  self.cooldown = 0
  self.squashed = nil
end

function Stomp:update(dt)
  if self.squashed then                       -- flat for a moment, then gone
    self.squashed = self.squashed - dt
    if self.squashed <= 0 then self:destroy() end
    return
  end
  self.cooldown = math.max(0, self.cooldown - dt)

  local x, y, z = self:worldPos()
  local step = self.speed * dt
  local hit = raycast(x, y, z, self.heading, 0, 0, step + self.sx / 2 + 0.1)
  self.walked = self.walked + step
  if (hit and hit ~= self) or self.walked > self.walkDistance then
    self.heading, self.walked = -self.heading, 0
  end
  self:move(self.heading * step, 0, 0)
  self:lookAt(x + self.heading, y, z)

  local p = findPlayer()
  if not p or self.cooldown > 0 then return end
  local px, py, pz = p:worldPos()
  local flat = math.sqrt((px - x) ^ 2 + (pz - z) ^ 2)
  local _, vy = p:vel()
  local top = y + self.sy / 2
  if flat < self.sx / 2 + 0.5 and py > top + 0.2 and py < top + 1.4 and vy <= 1 then
    p:setVel(nil, self.bounce, nil)
    self.cooldown = 0.3
    self:damage(1, p)
  elseif flat < self.sx / 2 + 0.6 and math.abs(py - y) < 1 then
    hurt(p, self.power, self)
    synth("hit")
    self.cooldown = 1
  end
end

function Stomp:damage(amount, from)
  if self.squashed then return end
  self.health = self.health - amount
  synth("jump", { freq = 500 })
  if self.health <= 0 then
    self.squashed = 0.4
    self.y = self.y - self.sy * 0.35
    self.sy = self.sy * 0.3
  end
end

return Stomp
