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

function OrbitCamera:update(dt)
  local target = self:findTarget()
  if not target then return end

  if self.lockOnClick and mbtnp(1) and not mouseLocked() then lockMouse(true) end
  if mouseLocked() or mbtn(2) or pads() > 0 then
    local dx, dy = look()
    self.yaw = self.yaw - dx * self.mouseSpeed
    self.pitch = clamp(self.pitch - dy * self.mouseSpeed, self.minPitch, self.maxPitch)
  end
  self.zoom = clamp(self.zoom - wheel() * 0.8, self.minDistance, self.maxDistance)

  -- where the camera sits on a sphere around the target
  local tx, ty, tz = target:worldPos()
  ty = ty + self.lookHeight
  local yawRad, pitchRad = math.rad(self.yaw), math.rad(self.pitch)
  local fx = -math.sin(yawRad) * math.cos(pitchRad)
  local fy = math.sin(pitchRad)
  local fz = -math.cos(yawRad) * math.cos(pitchRad)

  -- pull in closer if a wall is between the camera and the target
  local dist = self.zoom
  local hit, hitDist = raycast(tx, ty, tz, -fx, -fy, -fz, dist)
  if hit and hit ~= target then dist = math.max(1, hitDist - 0.3) end

  cam.pos(tx - fx * dist, ty - fy * dist, tz - fz * dist)
  cam.angles(self.yaw, self.pitch)
end

return OrbitCamera
