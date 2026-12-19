-- Spinning, bobbing coin. `self` is the coin object; `player` is a global from main.lua.
local Coin = {}

function Coin:init()
  self.base_y = self.y
  self.t = rnd(6)
end

function Coin:update(dt)
  self.t = self.t + dt
  self.ry = self.ry + 180 * dt
  self.y = self.base_y + math.sin(self.t * 3) * 0.15
  if self:touching(player) then
    collect_coin(self)
  end
end

return Coin
