-- @name Car
-- @category Movement
-- @about Arcade car: W/S to accelerate and brake/reverse, A/D to steer, Space for the handbrake.
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to a car-shaped object whose front points toward -Z.
-- Steering only works while the car is moving, like a real car.
-- Pair it with the follow camera for a chase view.

local CarController = {}

-- settings (change these)
CarController.maxSpeed = 18      -- top speed forward
CarController.reverseSpeed = 6   -- top speed backward
CarController.acceleration = 12  -- how quickly it speeds up
CarController.brakePower = 25    -- how quickly S slows it down
CarController.drag = 4           -- slow-down when you let go of the pedal
CarController.steering = 110     -- turning speed in degrees per second at full speed
CarController.grip = 6           -- higher = less sliding sideways

function CarController:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
  self.speed = 0
  self.slideX, self.slideZ = 0, 0
end

-- dt is the number of seconds since the last frame
function CarController:update(dt)
  -- move() returns left/right and forward/back input from -1 to 1
  local steer, pedal = move()

  if pedal > 0 then
    self.speed = math.min(self.maxSpeed, self.speed + self.acceleration * pedal * dt)
  elseif pedal < 0 then
    local rate = self.speed > 0 and self.brakePower or self.acceleration
    self.speed = math.max(-self.reverseSpeed, self.speed + rate * pedal * dt)
  else
    -- approach() moves speed toward 0 without overshooting
    self.speed = approach(self.speed, 0, self.drag * dt)
  end
  -- btn("a") is true while Space is held
  if btn("a") then self.speed = approach(self.speed, 0, self.brakePower * dt) end

  -- turning depends on speed (and flips when reversing)
  local turnAmount = clamp(self.speed / 6, -1, 1)
  self.ry = self.ry - steer * self.steering * turnAmount * dt

  -- velocity slowly catches up with the facing direction, so fast turns drift a little
  local forwardX, _, forwardZ = self:forward()
  local grip = btn("a") and self.grip * 0.25 or self.grip
  local blend = math.min(1, grip * dt)
  self.slideX = lerp(self.slideX, forwardX * self.speed, blend)
  self.slideZ = lerp(self.slideZ, forwardZ * self.speed, blend)
  -- nil in setVel keeps the current velocity on that axis (here, vertical gravity)
  self:setVel(self.slideX, nil, self.slideZ)
end

return CarController
