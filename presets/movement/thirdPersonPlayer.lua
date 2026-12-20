-- @name Third-person player
-- @category Movement
-- @about Walk relative to the camera (W = away from the camera), turn smoothly, run and jump.
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to your player object and add a camera script such as
-- the orbit camera or follow camera. Shift (B) runs, Space (A) jumps.

local ThirdPersonPlayer = {}

-- settings (change these)
ThirdPersonPlayer.speed = 6
ThirdPersonPlayer.runSpeed = 10
ThirdPersonPlayer.jumpPower = 9
ThirdPersonPlayer.turnSpeed = 10    -- how quickly the body turns toward the walking direction
ThirdPersonPlayer.airControl = 0.6  -- 1 = steer fully in the air, 0 = no steering

function ThirdPersonPlayer:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
end

function ThirdPersonPlayer:update(dt)
  local mx, my = move()

  -- camera directions flattened onto the ground
  local fx, _, fz = cam.forward()
  local flat = math.sqrt(fx * fx + fz * fz)
  if flat < 0.001 then fx, fz, flat = 0, -1, 1 end
  fx, fz = fx / flat, fz / flat
  local rx, rz = -fz, fx

  local speed = btn("b") and self.runSpeed or self.speed
  local wantX = (fx * my + rx * mx) * speed
  local wantZ = (fz * my + rz * mx) * speed

  local vx, _, vz = self:vel()
  local blend = self:grounded() and 1 or self.airControl * math.min(1, dt * 10)
  self:setVel(lerp(vx, wantX, blend), nil, lerp(vz, wantZ, blend))

  if math.abs(mx) + math.abs(my) > 0.1 then
    local want = math.deg(math.atan(-wantX, -wantZ))
    local diff = (want - self.ry + 540) % 360 - 180
    self.ry = self.ry + diff * math.min(1, dt * self.turnSpeed)
  end

  if btnp("a") and self:grounded() then
    self:setVel(nil, self.jumpPower, nil)
    synth("jump")
  end
end

return ThirdPersonPlayer
