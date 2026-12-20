-- @name Tank controls
-- @category Movement
-- @about Old-school tank controls: A/D turn on the spot, W/S drive forward and backward.
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to your player or vehicle. The front of the object is
-- its -Z side. Great for survival-horror style games or actual tanks.

local TankControls = {}

-- settings (change these)
TankControls.speed = 5          -- driving speed
TankControls.backSpeed = 3      -- reversing speed
TankControls.turnSpeed = 140    -- degrees per second
TankControls.jumpPower = 0      -- set above 0 to allow jumping with Space

function TankControls:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
end

function TankControls:update(dt)
  local turn, drive = move()
  self.ry = self.ry - turn * self.turnSpeed * dt

  local speed = drive > 0 and self.speed or self.backSpeed
  local fx, _, fz = self:forward()
  self:setVel(fx * drive * speed, nil, fz * drive * speed)

  if self.jumpPower > 0 and btnp("a") and self:grounded() then
    self:setVel(nil, self.jumpPower, nil)
  end
end

return TankControls
