-- Welcome to GameStudio!
-- init() runs once, update(dt) runs every frame, draw() is for the 2D HUD.
-- Objects placed in the editor are in scene.json; grab them with find("name").
-- Press Help > Lua API (or F1 to hide the editor) any time.

function init()
  -- style("retro")    -- these two lines reset the look every time you pressed Play;
  -- pixel(3)          -- the Look section of the project settings decides it now

  player_d = find("player_d")
  cam.pos(0, 5, 9)
  cam.look_at(0, 0, 0)
end

function update(dt)
  -- move() returns the WASD / arrow keys / left stick direction
  local mx, mz = move()
  player_d.x = player_d.x + mx * 5 * dt
  player_d.z = player_d.z + mz * 5 * dt

  if btnp("a") then           -- space / Z / gamepad A
    synth("jump")
  end
end

function draw()
  text("hello, gamestudio!", 4, 4, 7)
end
