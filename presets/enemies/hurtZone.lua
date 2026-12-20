-- @name Hurt Zone
-- @category Combat
-- @about A trigger area (lava, acid, poison gas) that keeps hurting whatever stands inside it.
-- @needs a static sensor body (added for you when makeSensor is true)
--
-- How to use: attach to a box covering the dangerous area, or to a trigger zone
-- made with Objects > Add trigger zone. Uses onEnter/onExit to track who is inside.
-- Change the settings below.

local HurtZone = {}

-- settings (change these)
HurtZone.power = 1         -- damage per tick
HurtZone.tick = 0.5        -- seconds between ticks
HurtZone.makeSensor = true -- turn this object into a trigger zone in init
HurtZone.glow = true       -- pulse the object's glow so it looks dangerous

local function findPlayer()
  return find("player") or findAll("player")[1]
end

local function hurt(target, amount, from)
  if not target or not target.alive then return end
  if target.damage then
    target:damage(amount, from)
  elseif target == findPlayer() then
    target.health = (target.health or 3) - amount
  end
end

function HurtZone:init()
  if self.makeSensor then self:body("static", { sensor = true }) end
  self.inside = {}   -- id -> { obj, time until next tick }
end

function HurtZone:onEnter(other)
  self.inside[other.id] = { obj = other, wait = 0 }
end

function HurtZone:onExit(other)
  self.inside[other.id] = nil
end

function HurtZone:update(dt)
  if self.glow then self.emissive = 0.4 + math.sin(time() * 4) * 0.3 end
  for id, e in pairs(self.inside) do
    if not e.obj.alive then
      self.inside[id] = nil
    else
      e.wait = e.wait - dt
      if e.wait <= 0 then
        e.wait = self.tick
        if e.obj.damage or e.obj == findPlayer() then
          hurt(e.obj, self.power, self)
          synth{ wave = "noise", freq = 200, dur = 0.1, vol = 0.2 }
        end
      end
    end
  end
end

return HurtZone
