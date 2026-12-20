-- @name Follow the player
-- @category Movement
-- @about A pet, sidekick or chaser that walks after the player and stops at a polite distance.
-- @needs a character body (or none). Looks for an object named "player" or tagged "player".
--
-- How to use: attach to the follower. Set stopDistance to 0 and raise the
-- speed to turn it into a chaser instead of a pet.

local FollowTarget = {}

-- settings (change these)
FollowTarget.targetName = "player"
FollowTarget.speed = 5
FollowTarget.stopDistance = 2    -- stays this far away
FollowTarget.giveUpDistance = 30 -- ignores the target when it is farther than this
FollowTarget.hasBody = true      -- set to false if the object has no physics body
FollowTarget.turnSpeed = 8

function FollowTarget:findTarget()
  if self.target and self.target.alive then return self.target end
  self.target = find(self.targetName) or findAll(self.targetName)[1]
  return self.target
end

function FollowTarget:update(dt)
  local target = self:findTarget()
  local vx, vz = 0, 0
  if target and target ~= self then
    local x, _, z = self:worldPos()
    local tx, _, tz = target:worldPos()
    local dx, dz = tx - x, tz - z
    local dist = math.sqrt(dx * dx + dz * dz)
    if dist > self.stopDistance and dist < self.giveUpDistance then
      -- slow down gently as it gets close
      local speed = self.speed * math.min(1, (dist - self.stopDistance) / 1.5)
      vx, vz = dx / dist * speed, dz / dist * speed
    end
    if dist > 0.01 and dist < self.giveUpDistance then
      local want = math.deg(math.atan(-dx, -dz))
      local diff = (want - self.ry + 540) % 360 - 180
      self.ry = self.ry + diff * math.min(1, dt * self.turnSpeed)
    end
  end

  if self.hasBody then
    self:setVel(vx, nil, vz)
  else
    self:move(vx * dt, 0, vz * dt)
  end
end

return FollowTarget
