-- @name Hover craft
-- @category Movement
-- @about Floats above the ground and glides with slippery momentum. W/S thrust, A/D turn, Space boosts.
-- @needs a character body (Inspector > Physics, kind "character") (auto-added if missing)
--
-- How to use: attach to a vehicle whose front points toward -Z. It keeps
-- hovering at a fixed height over whatever is below it, bobbing gently.

local HoverCraft = {}

-- settings (change these)
HoverCraft.hoverHeight = 1.2  -- gap between the bottom of the craft and the ground
HoverCraft.springPower = 8    -- how firmly it holds that height
HoverCraft.thrust = 14        -- forward push
HoverCraft.boost = 2          -- thrust multiplier while holding Space
HoverCraft.turnSpeed = 120    -- degrees per second
HoverCraft.friction = 0.8     -- how fast it drifts to a stop (lower = more slide)
HoverCraft.maxSpeed = 20
HoverCraft.tilt = 12          -- visual lean when turning, in degrees

-- distance from the centre to the bottom (capsules are twice as tall as their scale)
local function halfHeight(o)
  if o.mesh == "capsule" then return o.sy end
  return o.sy * 0.5
end

function HoverCraft:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
end

function HoverCraft:update(dt)
  local turn, push = move()
  self.ry = self.ry - turn * self.turnSpeed * dt
  self.rz = lerp(self.rz, turn * self.tilt, math.min(1, dt * 6))

  local vx, vy, vz = self:vel()
  local fx, _, fz = self:forward()
  local power = self.thrust * push * (btn("a") and self.boost or 1)
  vx = vx + fx * power * dt
  vz = vz + fz * power * dt

  -- glide: lose a little speed every frame, and never go faster than maxSpeed
  local keep = math.max(0, 1 - self.friction * dt)
  vx, vz = vx * keep, vz * keep
  local flat = math.sqrt(vx * vx + vz * vz)
  if flat > self.maxSpeed then vx, vz = vx / flat * self.maxSpeed, vz / flat * self.maxSpeed end

  -- hover: look straight down and steer the height like a spring
  local x, y, z = self:worldPos()
  local bottom = y - halfHeight(self) - 0.05
  local hit, dist = raycast(x, bottom, z, 0, -1, 0, self.hoverHeight * 3)
  if hit then
    local bob = math.sin(time() * 2) * 0.08
    local wantY = y + (self.hoverHeight + bob - dist)
    vy = (wantY - y) * self.springPower
  end

  self:setVel(vx, vy, vz)
end

return HoverCraft
