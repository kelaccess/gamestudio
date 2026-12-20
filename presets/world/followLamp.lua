-- @name Follow lamp
-- @category Effects
-- @about A glowing wisp that floats beside the player and lights the way.
-- @needs nothing
--
-- How to use: attach to a small sphere. Great for caves and night levels.
-- If the player is missing it just hovers where it is.

local FollowLamp = {}

-- settings (change these)
FollowLamp.target = "player"   -- name of the object to follow
FollowLamp.offsetX = 1.2       -- where to float, relative to the target
FollowLamp.offsetY = 1.8
FollowLamp.offsetZ = 0
FollowLamp.smooth = 4          -- higher = sticks closer, lower = lazier
FollowLamp.lightColor = 0xfff2c0
FollowLamp.range = 12
FollowLamp.brightness = 1.5

function FollowLamp:init()
  self.unlit = true
  self.emissive = 1
  self.floatTime = rnd(6)
  self:light(self.lightColor, self.range, self.brightness)
end

function FollowLamp:update(dt)
  self.floatTime = self.floatTime + dt
  local who = find(self.target)
  if not who then return end
  local tx, ty, tz = who:worldPos()
  ty = ty + self.offsetY + math.sin(self.floatTime * 2) * 0.15
  local k = math.min(1, self.smooth * dt)
  self.x = lerp(self.x, tx + self.offsetX, k)
  self.y = lerp(self.y, ty, k)
  self.z = lerp(self.z, tz + self.offsetZ, k)
end

return FollowLamp
