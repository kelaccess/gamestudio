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
local function halfHeight(obj)
  if obj.mesh == "capsule" then return obj.sy end
  return obj.sy * 0.5
end

function HoverCraft:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
end

-- dt is the number of seconds since the last frame
function HoverCraft:update(dt)
  -- move() returns left/right and forward/back input from -1 to 1
  local turn, push = move()
  self.ry = self.ry - turn * self.turnSpeed * dt
  self.rz = lerp(self.rz, turn * self.tilt, math.min(1, dt * 6))

  local velX, velY, velZ = self:vel()
  local forwardX, _, forwardZ = self:forward()
  -- btn("a") is true while Space is held
  local power = self.thrust * push * (btn("a") and self.boost or 1)
  velX = velX + forwardX * power * dt
  velZ = velZ + forwardZ * power * dt

  -- glide: lose a little speed every frame, and never go faster than maxSpeed
  local keep = math.max(0, 1 - self.friction * dt)
  velX, velZ = velX * keep, velZ * keep
  local flatSpeed = math.sqrt(velX * velX + velZ * velZ)
  if flatSpeed > self.maxSpeed then
    velX = velX / flatSpeed * self.maxSpeed
    velZ = velZ / flatSpeed * self.maxSpeed
  end

  -- hover: look straight down and steer the height like a spring
  local posX, posY, posZ = self:worldPos()
  local bottom = posY - halfHeight(self) - 0.05
  -- raycast() shoots an invisible line straight down to measure height above ground
  local hit, distance = raycast(posX, bottom, posZ, 0, -1, 0, self.hoverHeight * 3)
  if hit then
    local bob = math.sin(time() * 2) * 0.08
    local wantY = posY + (self.hoverHeight + bob - distance)
    velY = (wantY - posY) * self.springPower
  end

  self:setVel(velX, velY, velZ)
end

return HoverCraft
