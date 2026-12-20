-- @name Music zone
-- @category World
-- @about Switches to a different song while the player is inside this area.
-- @needs a music file in your assets (set the track below)
--
-- How to use: attach to a box stretched over the area (a cave, a shop, a boss room).
-- It turns itself into an invisible trigger zone. When the player leaves,
-- outsideTrack plays again (or the music stops if that is empty).

local MusicZone = {}

-- settings (change these)
MusicZone.track = "assets/music.ogg"   -- song to play inside
MusicZone.outsideTrack = ""            -- song to go back to outside ("" = silence)
MusicZone.volume = 0.7
MusicZone.target = "player"            -- who switches the music
MusicZone.showZone = false             -- true = keep the box visible

function MusicZone:init()
  -- sensor = true turns this into a trigger zone that detects overlaps without blocking movement
  self:body("static", { sensor = true })
  self.visible = self.showZone
end

function MusicZone:onEnter(other)
  if other.name ~= self.target or self.track == "" then return end
  music(self.track, self.volume)
end

function MusicZone:onExit(other)
  if other.name ~= self.target then return end
  if self.outsideTrack ~= "" then
    music(self.outsideTrack, self.volume)
  else
    stopMusic()
  end
end

return MusicZone
