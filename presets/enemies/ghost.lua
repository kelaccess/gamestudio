-- @name Ghost
-- @category Enemies
-- @about Floats straight through walls toward the player, but freezes and fades while you look at it.
-- @needs no body (that is how it passes through walls)
--
-- How to use: attach to a see-through sphere or model. After it touches the
-- player it vanishes and creeps back from somewhere else. Change the settings below.

local Ghost = {}

-- settings (change these)
Ghost.speed = 1.5
Ghost.shy = true          -- stops moving while the camera looks at it
Ghost.shyAngle = 35       -- "looking at it" means within this many degrees of the view centre
Ghost.hoverHeight = 1.2   -- reappears this high above the player's centre
Ghost.respawnTime = 2
Ghost.respawnDistance = 8
Ghost.power = 1
Ghost.health = 2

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

local function watched(self)
  local camX, camY, camZ = cam.pos()
  local camDirX, camDirY, camDirZ = cam.forward()
  -- worldPos() gives this ghost's actual position in the 3D scene
  local ghostX, ghostY, ghostZ = self:worldPos()
  local dirX, dirY, dirZ = ghostX - camX, ghostY - camY, ghostZ - camZ
  local distance = math.max(math.sqrt(dirX * dirX + dirY * dirY + dirZ * dirZ), 0.01)
  local alignment = (dirX * camDirX + dirY * camDirY + dirZ * camDirZ) / distance
  return alignment > math.cos(math.rad(self.shyAngle))
end

function Ghost:init()
  self.elapsedTime = rnd(6)
  self.hidden = 0
  self.alpha = 0.6
end

-- dt is the seconds passed since the last frame
function Ghost:update(dt)
  self.elapsedTime = self.elapsedTime + dt
  local player = findPlayer()
  if not player then return end
  local playerX, playerY, playerZ = player:worldPos()

  if self.hidden > 0 then                    -- gone for a while, then pops up elsewhere
    self.hidden = self.hidden - dt
    if self.hidden <= 0 then
      local angle = rnd(math.pi * 2)
      self:setPos(
        playerX + math.cos(angle) * self.respawnDistance,
        playerY + self.hoverHeight,
        playerZ + math.sin(angle) * self.respawnDistance
      )
      self.visible = true
    end
    return
  end

  local isWatched = self.shy and watched(self)
  -- approach() smoothly moves a value toward a target by at most the step amount
  self.alpha = approach(self.alpha, isWatched and 0.2 or 0.6, dt * 2)
  if not isWatched then
    local ghostX, ghostY, ghostZ = self:worldPos()
    local dirX, dirY, dirZ = playerX - ghostX, playerY + 0.3 - ghostY, playerZ - ghostZ
    local distance = math.max(math.sqrt(dirX * dirX + dirY * dirY + dirZ * dirZ), 0.01)
    local step = self.speed * dt
    self:move(
      dirX / distance * step,
      dirY / distance * step + math.sin(self.elapsedTime * 3) * 0.3 * dt,
      dirZ / distance * step
    )
    -- lookAt() rotates the ghost to face the player
    self:lookAt(playerX, ghostY, playerZ)
  end

  -- dist() measures straight-line distance in metres to another object
  if self:dist(player) < 1 then
    hurt(player, self.power, self)
    synth{ wave = "sine", freq = 600, slide = -900, dur = 0.4, vol = 0.3, vibrato = 8 }
    self.visible = false
    self.hidden = self.respawnTime
  end
end

-- damage() is the standard function other scripts call to hurt this enemy
function Ghost:damage(amount, from)
  if self.hidden > 0 then return end
  self.health = self.health - amount
  if self.health <= 0 then
    synth("lose")
    self:destroy()
  end
end

return Ghost
