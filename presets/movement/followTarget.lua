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

-- dt is the number of seconds since the last frame
function FollowTarget:update(dt)
  local target = self:findTarget()
  local velX, velZ = 0, 0
  if target and target ~= self then
    local posX, _, posZ = self:worldPos()
    local targetX, _, targetZ = target:worldPos()
    local deltaX, deltaZ = targetX - posX, targetZ - posZ
    local distance = math.sqrt(deltaX * deltaX + deltaZ * deltaZ)
    if distance > self.stopDistance and distance < self.giveUpDistance then
      -- slow down gently as it gets close
      local speed = self.speed * math.min(1, (distance - self.stopDistance) / 1.5)
      velX, velZ = deltaX / distance * speed, deltaZ / distance * speed
    end
    if distance > 0.01 and distance < self.giveUpDistance then
      local targetAngle = math.deg(math.atan(-deltaX, -deltaZ))
      local angleDiff = (targetAngle - self.ry + 540) % 360 - 180
      self.ry = self.ry + angleDiff * math.min(1, dt * self.turnSpeed)
    end
  end

  if self.hasBody then
    -- nil in setVel keeps the current vertical velocity (gravity)
    self:setVel(velX, nil, velZ)
  else
    self:move(velX * dt, 0, velZ * dt)
  end
end

return FollowTarget
