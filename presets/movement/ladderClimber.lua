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

-- is point posX, posY, posZ inside this (unrotated) box object?
local function inside(box, posX, posY, posZ)
  local boxX, boxY, boxZ = box:worldPos()
  return math.abs(posX - boxX) <= box.sx / 2 and math.abs(posY - boxY) <= box.sy / 2 + 0.5
    and math.abs(posZ - boxZ) <= box.sz / 2
end

function LadderClimber:init()
  if self.bodyKind ~= "character" and self.bodyKind ~= "dynamic" then
    self:body("character")
  end
end

-- dt is the number of seconds since the last frame
function LadderClimber:update(dt)
  local posX, posY, posZ = self:worldPos()
  local onLadder = false
  for _, ladder in ipairs(findAll(self.ladderTag)) do
    if ladder ~= self and inside(ladder, posX, posY, posZ) then onLadder = true break end
  end

  -- move() returns left/right and forward/back input from -1 to 1
  local moveX, moveY = move()
  local forwardX, _, forwardZ = cam.forward()
  local flatLength = math.sqrt(forwardX * forwardX + forwardZ * forwardZ)
  if flatLength < 0.001 then forwardX, forwardZ, flatLength = 0, -1, 1 end
  forwardX, forwardZ = forwardX / flatLength, forwardZ / flatLength

  -- btnp("a") is true on the single frame Space is pressed
  if onLadder and not btnp("a") then
    -- on the ladder: up/down climbs, left/right shuffles sideways, gravity is cancelled
    local rightX, rightZ = -forwardZ, forwardX
    self:setVel(rightX * moveX * self.climbSpeed * 0.5, moveY * self.climbSpeed, rightZ * moveX * self.climbSpeed * 0.5)
    return
  end

  local wantX = forwardX * moveY - forwardZ * moveX
  local wantZ = forwardZ * moveY + forwardX * moveX
  -- nil in setVel keeps the current velocity on that axis
  self:setVel(wantX * self.speed, nil, wantZ * self.speed)
  if math.abs(moveX) + math.abs(moveY) > 0.1 then
    self.ry = math.deg(math.atan(-wantX, -wantZ))
  end
  if btnp("a") and (self:grounded() or onLadder) then
    self:setVel(nil, self.jumpPower, nil)
  end
end

return LadderClimber
