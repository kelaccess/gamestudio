-- @name Sliding door
-- @category World
-- @about A solid door that slides open when the player comes close and shuts behind them.
-- @needs nothing (it gives itself a kinematic body)
--
-- How to use: attach to a door-shaped box. By default it slides up into the
-- ceiling; set slideX/slideZ instead of slideY to make it slide sideways.

local SlidingDoor = {}

-- settings (change these)
SlidingDoor.target = "player"   -- name of the object that opens it
SlidingDoor.openRange = 4       -- how close it has to be
SlidingDoor.slideX = 0          -- how far the door moves when open (x, y, z)
SlidingDoor.slideY = 3.5
SlidingDoor.slideZ = 0
SlidingDoor.speed = 1.5         -- 1 = takes one second to open fully
SlidingDoor.locked = false      -- true = stays shut (another script can set it to false)

function SlidingDoor:init()
  self:body("kinematic")
  self.shutX, self.shutY, self.shutZ = self.x, self.y, self.z
  self.amount = 0   -- 0 = shut, 1 = fully open
end

function SlidingDoor:update(dt)
  local targetObj = find(self.target)
  local wantOpen = false
  if targetObj and not self.locked then
    -- Measure from where the door sits when shut, so it doesn't close as it slides away
    local targetX, targetY, targetZ = targetObj:worldPos()
    local offsetX, offsetY, offsetZ = targetX - self.shutX, targetY - self.shutY, targetZ - self.shutZ
    local distance = math.sqrt(offsetX * offsetX + offsetY * offsetY + offsetZ * offsetZ)
    wantOpen = distance < self.openRange
  end
  local goal = wantOpen and 1 or 0
  if goal ~= self.amount and (self.amount == 0 or self.amount == 1) then
    synth({ wave = "saw", freq = 90, slide = wantOpen and 60 or -40, dur = 0.3, vol = 0.15 })
  end
  -- approach moves smoothly toward goal without overshooting; dt is seconds since last frame
  self.amount = approach(self.amount, goal, self.speed * dt)
  -- Smoothstep curve eases the start and end of the slide
  local easedAmount = self.amount * self.amount * (3 - 2 * self.amount)
  self.x = self.shutX + self.slideX * easedAmount
  self.y = self.shutY + self.slideY * easedAmount
  self.z = self.shutZ + self.slideZ * easedAmount
end

return SlidingDoor
