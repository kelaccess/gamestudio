-- @name Orbit camera
-- @category Camera
-- @about Circles around the player with the mouse (or right stick); the mouse wheel zooms.
-- @needs nothing. Orbits an object named "player" (or the first one tagged "player").
--
-- How to use: add an empty object and attach this script. Click the game to
-- capture the mouse (Esc releases it), or hold the right mouse button to drag.
-- Pairs nicely with the third-person player script.

local OrbitCamera = {}

-- settings (change these)
OrbitCamera.targetName = "player"
OrbitCamera.distance = 8
OrbitCamera.minDistance = 3
OrbitCamera.maxDistance = 16
OrbitCamera.mouseSpeed = 0.2
OrbitCamera.minPitch = -70     -- looking down limit
OrbitCamera.maxPitch = 20      -- looking up limit
OrbitCamera.lookHeight = 1     -- orbit around this point above the target
OrbitCamera.lockOnClick = true -- capture the mouse with a left click

function OrbitCamera:init()
  self.yaw = 0
  self.pitch = -20
  self.zoom = self.distance
end

function OrbitCamera:findTarget()
  if self.target and self.target.alive then return self.target end
  self.target = find(self.targetName) or findAll(self.targetName)[1]
  return self.target
end

-- dt is the number of seconds since the last frame
function OrbitCamera:update(dt)
  local target = self:findTarget()
  if not target then return end

  -- mbtnp(1) is left mouse button clicked; mbtn(2) is right mouse button held
  if self.lockOnClick and mbtnp(1) and not mouseLocked() then lockMouse(true) end
  if mouseLocked() or mbtn(2) or pads() > 0 then
    -- look() returns mouse or right-stick movement since the last frame
    local lookX, lookY = look()
    self.yaw = self.yaw - lookX * self.mouseSpeed
    self.pitch = clamp(self.pitch - lookY * self.mouseSpeed, self.minPitch, self.maxPitch)
  end
  self.zoom = clamp(self.zoom - wheel() * 0.8, self.minDistance, self.maxDistance)

  -- where the camera sits on a sphere around the target
  local targetX, targetY, targetZ = target:worldPos()
  targetY = targetY + self.lookHeight
  local yawRad, pitchRad = math.rad(self.yaw), math.rad(self.pitch)
  local forwardX = -math.sin(yawRad) * math.cos(pitchRad)
  local forwardY = math.sin(pitchRad)
  local forwardZ = -math.cos(yawRad) * math.cos(pitchRad)

  -- pull in closer if a wall is between the camera and the target
  local distance = self.zoom
  -- raycast() shoots an invisible line to check for walls blocking the view
  local hit, hitDistance = raycast(targetX, targetY, targetZ, -forwardX, -forwardY, -forwardZ, distance)
  if hit and hit ~= target then distance = math.max(1, hitDistance - 0.3) end

  cam.pos(targetX - forwardX * distance, targetY - forwardY * distance, targetZ - forwardZ * distance)
  cam.angles(self.yaw, self.pitch)
end

return OrbitCamera
