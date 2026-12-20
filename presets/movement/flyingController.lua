-- @name Flying
-- @category Movement
-- @about Fly freely like a plane or spaceship: W/S pitch, A/D turn, Space speeds up, Shift slows down.
-- @needs nothing (no body, or a kinematic body if it should push things)
--
-- How to use: attach to a plane or ship whose nose points toward -Z.
-- It always keeps some forward speed. Banks into turns automatically.
-- Pair it with the follow camera.

local FlyingController = {}

-- settings (change these)
FlyingController.minSpeed = 4
FlyingController.maxSpeed = 30
FlyingController.startSpeed = 10
FlyingController.throttle = 12    -- how quickly Space/Shift change the speed
FlyingController.pitchSpeed = 70  -- degrees per second
FlyingController.turnSpeed = 80   -- degrees per second
FlyingController.bankAngle = 35   -- how far it leans into turns
FlyingController.invertPitch = false
FlyingController.minHeight = 0.5  -- never dive below this height

function FlyingController:init()
  self.yaw = self.ry
  self.pitch = self.rx
  self.flySpeed = self.startSpeed
end

-- dt is the number of seconds since the last frame
function FlyingController:update(dt)
  -- move() returns left/right and forward/back input from -1 to 1
  local turn, climb = move()
  if self.invertPitch then climb = -climb end

  -- btn("a") is Space (speed up), btn("b") is Shift (slow down)
  if btn("a") then self.flySpeed = self.flySpeed + self.throttle * dt end
  if btn("b") then self.flySpeed = self.flySpeed - self.throttle * dt end
  self.flySpeed = clamp(self.flySpeed, self.minSpeed, self.maxSpeed)

  self.yaw = self.yaw - turn * self.turnSpeed * dt
  self.pitch = clamp(self.pitch + climb * self.pitchSpeed * dt, -80, 80)
  self.ry = self.yaw
  self.rx = self.pitch
  self.rz = lerp(self.rz, -turn * self.bankAngle, math.min(1, dt * 4))

  -- fly toward where the nose points
  local yawRad, pitchRad = math.rad(self.yaw), math.rad(self.pitch)
  local dirX = -math.sin(yawRad) * math.cos(pitchRad)
  local dirY = math.sin(pitchRad)
  local dirZ = -math.cos(yawRad) * math.cos(pitchRad)
  self:move(dirX * self.flySpeed * dt, dirY * self.flySpeed * dt, dirZ * self.flySpeed * dt)

  if self.y < self.minHeight then
    self.y = self.minHeight
    if self.pitch < 0 then self.pitch = 0 end
  end
end

return FlyingController
