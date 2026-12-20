-- @name Sound emitter
-- @category World
-- @about Plays a sound over and over while the player is close; louder the closer they get.
-- @needs nothing
--
-- How to use: attach to a fountain, machine, bird or anything that makes noise.
-- Set soundFile to a file in your assets to use it instead of the built-in synth.

local SoundEmitter = {}

-- settings (change these)
SoundEmitter.target = "player"   -- who has to be close to hear it
SoundEmitter.hearRange = 10      -- silent beyond this distance
SoundEmitter.interval = 1.5      -- seconds between sounds
SoundEmitter.randomGap = 0.5     -- extra random wait so it sounds natural
SoundEmitter.synthPreset = "blip"  -- jump coin hit explode laser powerup blip step lose
SoundEmitter.soundFile = ""      -- e.g. "assets/bird.wav" (overrides synthPreset)
SoundEmitter.volume = 1

function SoundEmitter:init()
  self.soundTimer = rnd(self.interval)
end

function SoundEmitter:update(dt)
  -- dt is the seconds since the last frame
  self.soundTimer = self.soundTimer - dt
  if self.soundTimer > 0 then return end
  self.soundTimer = self.interval + rnd(self.randomGap)

  local targetObj = find(self.target)
  if not targetObj then return end
  local distance = self:dist(targetObj)
  if distance >= self.hearRange then return end

  local loudness = self.volume * (1 - distance / self.hearRange)
  if self.soundFile ~= "" then
    sfx(self.soundFile, loudness)
  else
    synth(self.synthPreset, { vol = 0.3 * loudness })
  end
end

return SoundEmitter
