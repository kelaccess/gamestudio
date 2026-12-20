-- @name Camera shake
-- @category Camera
-- @about Adds screen shake on top of any other camera script. Call shakeCamera() or obj:shake() from anywhere.
-- @needs nothing
--
-- How to use: add an empty object, attach this script, and keep your normal
-- camera script on another object. Then, from any script:
--   shakeCamera()            -- a medium shake
--   shakeCamera(0.6, 0.5)    -- strength, seconds
--   find("shaker"):shake(1)  -- the same, if you named this object "shaker"
-- Press K while playing to test it (set testKey to "" to turn that off).

local CameraShake = {}

-- settings (change these)
CameraShake.strength = 0.3   -- default shake size
CameraShake.duration = 0.35  -- default shake length, in seconds
CameraShake.testKey = "k"

function CameraShake:init()
  self.left, self.total, self.power = 0, 1, 0
  self.offX, self.offY, self.offZ = 0, 0, 0
  local shaker = self
  shakeCamera = function(strength, seconds) shaker:shake(strength, seconds) end
end

function CameraShake:shake(strength, seconds)
  self.power = math.max(self.power * self.left / self.total, strength or self.strength)
  self.total = seconds or self.duration
  self.left = self.total
end

-- dt is the number of seconds since the last frame
function CameraShake:update(dt)
  -- keyp() is true on the single frame the key is pressed
  if self.testKey ~= "" and keyp(self.testKey) then self:shake() end

  -- take back last frame's offset if no other camera script moved the camera since
  local camX, camY, camZ = cam.pos()
  if self.shakenX and camX == self.shakenX and camY == self.shakenY and camZ == self.shakenZ then
    cam.pos(camX - self.offX, camY - self.offY, camZ - self.offZ)
  end
  self.offX, self.offY, self.offZ = 0, 0, 0
  self.shakenX = nil
  if self.left > 0 then self.left = self.left - dt end
end

-- draw runs after every update, so the shake goes on top of the final camera position
function CameraShake:draw()
  if self.left <= 0 then return end
  local amount = self.power * (self.left / self.total)
  self.offX, self.offY, self.offZ = rnd(2 * amount) - amount, rnd(2 * amount) - amount, rnd(2 * amount) - amount
  local camX, camY, camZ = cam.pos()
  self.shakenX, self.shakenY, self.shakenZ = cam.pos(camX + self.offX, camY + self.offY, camZ + self.offZ)
end

return CameraShake
