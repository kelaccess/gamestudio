-- @name Hopper
-- @category Enemies
-- @about [Beta, untested] Hops toward the player every so often, like a frog or a bouncy slime.
-- @needs a dynamic body (the script adds one if missing) and a player named or tagged "player"
--
-- How to use: attach to a small object standing on the ground. Change the settings below.

local Hopper = {}

-- settings (change these)
Hopper.jumpPower = 7     -- how high each hop goes
Hopper.hopSpeed = 4      -- how fast it moves forward during a hop
Hopper.waitTime = 1.2    -- seconds to rest between hops
Hopper.range = 12        -- only hops toward the player inside this distance
Hopper.sound = "jump"

function Hopper:init()
  self.wait = rnd(self.waitTime)  -- random start so hoppers don't jump in sync
  if not self.body then
    self:body("dynamic")
  end
end

function Hopper:update(dt)
  local player = find("player") or findAll("player")[1]
  if not player or not self:grounded() then return end
  self.wait = self.wait - dt
  if self.wait > 0 then return end
  local dx, dz = player.x - self.x, player.z - self.z
  local dist = math.sqrt(dx * dx + dz * dz)
  if dist > self.range or dist < 0.01 then return end
  self.wait = self.waitTime
  -- Face the player and jump toward it
  self.ry = math.deg(math.atan(-dx, -dz))
  self:setVel(dx / dist * self.hopSpeed, self.jumpPower, dz / dist * self.hopSpeed)
  sfx(self.sound, 0.5)
end

return Hopper
