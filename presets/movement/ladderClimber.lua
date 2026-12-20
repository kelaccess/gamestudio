-- @name Ladder climber
-- @category Movement
-- @about Walks relative to the camera; inside a zone tagged "ladder" W/S climb up and down instead.
-- @needs a character body, plus trigger zones tagged "ladder" placed over your ladders (auto-added if missing)
--
-- How to use: attach to your player object. Add a trigger zone (Shift+0) that
-- covers each ladder and set its Tag to "ladder" (no rotation on the zone).
-- Space jumps off the ladder.

local LadderClimber = {}

-- settings (change these)
LadderClimber.speed = 6
LadderClimber.jumpPower = 9
LadderClimber.climbSpeed = 4
LadderClimber.ladderTag = "ladder"

-- is point x, y, z inside this (unrotated) box object?
local function inside(box, x, y, z)
  local bx, by, bz = box:worldPos()
  return math.abs(x - bx) <= box.sx / 2 and math.abs(y - by) <= box.sy / 2 + 0.5
    and math.abs(z - bz) <= box.sz / 2
end

function LadderClimber:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
end

function LadderClimber:update(dt)
  local x, y, z = self:worldPos()
  local onLadder = false
  for _, ladder in ipairs(findAll(self.ladderTag)) do
    if ladder ~= self and inside(ladder, x, y, z) then onLadder = true break end
  end

  local mx, my = move()
  local fx, _, fz = cam.forward()
  local flat = math.sqrt(fx * fx + fz * fz)
  if flat < 0.001 then fx, fz, flat = 0, -1, 1 end
  fx, fz = fx / flat, fz / flat

  if onLadder and not btnp("a") then
    -- on the ladder: up/down climbs, left/right shuffles sideways, gravity is cancelled
    local rx, rz = -fz, fx
    self:setVel(rx * mx * self.climbSpeed * 0.5, my * self.climbSpeed, rz * mx * self.climbSpeed * 0.5)
    return
  end

  local wantX, wantZ = fx * my - fz * mx, fz * my + fx * mx
  self:setVel(wantX * self.speed, nil, wantZ * self.speed)
  if math.abs(mx) + math.abs(my) > 0.1 then
    self.ry = math.deg(math.atan(-wantX, -wantZ))
  end
  if btnp("a") and (self:grounded() or onLadder) then
    self:setVel(nil, self.jumpPower, nil)
  end
end

return LadderClimber
