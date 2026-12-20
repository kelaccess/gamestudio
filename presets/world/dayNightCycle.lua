-- @name Day/night cycle
-- @category World
-- @about Moves the sun across the sky and fades the sky, light and fog from day to night and back.
-- @needs nothing
--
-- How to use: attach to any object (an empty one is best); only one per scene.
-- Other scripts can read `hour` on this object (0-24) to switch lamps on at night.

local DayNightCycle = {}

-- settings (change these)
DayNightCycle.dayLength = 60    -- seconds for one full day
DayNightCycle.startHour = 8     -- 0-24, where the day starts (12 = noon)
DayNightCycle.useFog = true

-- looks for each time of day: sky top, sky bottom, sun colour, sun strength, ambient, ambient strength
local looks = {
  { hour = 0,  top = { 0.02, 0.02, 0.06 }, bottom = { 0.08, 0.1, 0.22 }, sun = { 0.45, 0.5, 0.8 }, sunPower = 0.15, amb = { 0.16, 0.19, 0.35 }, ambPower = 0.35 },
  { hour = 6,  top = { 0.3, 0.35, 0.6 },   bottom = { 0.98, 0.6, 0.4 },  sun = { 1, 0.65, 0.4 },     sunPower = 0.6,  amb = { 0.6, 0.5, 0.55 },   ambPower = 0.4 },
  { hour = 12, top = { 0.31, 0.53, 0.85 }, bottom = { 0.89, 0.93, 0.96 }, sun = { 1, 0.95, 0.85 },  sunPower = 1.05, amb = { 0.66, 0.72, 0.85 }, ambPower = 0.5 },
  { hour = 18, top = { 0.35, 0.3, 0.55 },  bottom = { 1, 0.5, 0.3 },     sun = { 1, 0.55, 0.3 },     sunPower = 0.6,  amb = { 0.6, 0.45, 0.5 },   ambPower = 0.4 },
  { hour = 24, top = { 0.02, 0.02, 0.06 }, bottom = { 0.08, 0.1, 0.22 }, sun = { 0.45, 0.5, 0.8 }, sunPower = 0.15, amb = { 0.16, 0.19, 0.35 }, ambPower = 0.35 },
}

-- lerp blends smoothly from colorA to colorB using progress (0 = start, 1 = end)
local function mixColor(colorA, colorB, progress)
  return {
    lerp(colorA[1], colorB[1], progress),
    lerp(colorA[2], colorB[2], progress),
    lerp(colorA[3], colorB[3], progress),
  }
end

function DayNightCycle:init()
  self.hour = self.startHour % 24
end

function DayNightCycle:update(dt)
  -- Advance clock using dt (seconds since last frame) and wrap at 24 hours
  self.hour = (self.hour + dt / self.dayLength * 24) % 24
  local index = 1
  while looks[index + 1].hour <= self.hour do index = index + 1 end
  local fromLook, toLook = looks[index], looks[index + 1]
  local progress = (self.hour - fromLook.hour) / (toLook.hour - fromLook.hour)

  local bottomColor = mixColor(fromLook.bottom, toLook.bottom, progress)
  sky(mixColor(fromLook.top, toLook.top, progress), bottomColor)
  ambient(mixColor(fromLook.amb, toLook.amb, progress), lerp(fromLook.ambPower, toLook.ambPower, progress))

  -- Sun rises in the east at 6, is overhead at 12, sets at 18; at night the
  -- same light becomes a dim moon on the opposite side of the sky
  local angle = (self.hour - 6) / 24 * math.pi * 2
  local sunX, sunY = math.cos(angle), math.sin(angle)
  if sunY < 0 then sunX, sunY = -sunX, -sunY end
  sun(sunX, math.max(sunY, 0.15), 0.3, mixColor(fromLook.sun, toLook.sun, progress), lerp(fromLook.sunPower, toLook.sunPower, progress))

  if self.useFog then fog(40, 140, bottomColor) end
end

return DayNightCycle
