-- GameStudio tech demo
-- Everything here uses the public Lua API: scene objects from scene.json,
-- procedural level building, physics, object scripts, lights, synth sound,
-- the pixel/retro pipeline and a HUD with clickable buttons.

local palettes = { "none", "pico8", "sweetie16", "endesga32", "nes", "gameboy", "cga" }
local pal_i = 1
local dithers = { 0, 0.5, 1 }
local dither_i = 1
local score, total = 0, 0
local yaw, pitch = 0, -14
local night = false
local show_help = true
local msg, msg_t = "", 0
local balls, bits = {}, {}
local hud_buttons = {}
local SPAWN = { 0, 1.2, 14 }

local pixel_sizes = { 1, 2, 3, 4, 6 }
local cam_dist = 8
local crystal, tower
local shoot_cd, rain_t = 0, 0
local MAX_BALLS, MAX_BITS = 40, 90

local function flash(s) msg, msg_t = s, 2.2; synth("blip") end

local function set_day()
  sky(0x4f86d9, 0xe4ecf5)
  sun(0.55, 0.8, 0.35, 0xfff0d6, 1.05)
  ambient(0xa8b8d8, 0.5)
  fog(45, 150, 0xe4ecf5)
end

local function set_night()
  sky(0x04050d, 0x1a1f3d)
  sun(-0.3, 0.6, -0.6, 0x7080c0, 0.18)
  ambient(0x2a3058, 0.35)
  fog(18, 80, 0x161a33)
end

-- hue (0..1) to a 0xRRGGBB colour, for the rainbow-ish city and orbs
local function hsv(h, s, v)
  local i = math.floor(h * 6) % 6
  local f = h * 6 - math.floor(h * 6)
  local p, q, t = v * (1 - s), v * (1 - f * s), v * (1 - (1 - f) * s)
  local r, g, b
  if i == 0 then r, g, b = v, t, p
  elseif i == 1 then r, g, b = q, v, p
  elseif i == 2 then r, g, b = p, v, t
  elseif i == 3 then r, g, b = p, q, v
  elseif i == 4 then r, g, b = t, p, v
  else r, g, b = v, p, q end
  return flr(r * 255) * 65536 + flr(g * 255) * 256 + flr(b * 255)
end

-- game look preset ("retro", "modern", "ps1", "n64", "clean")
local function set_look(name)
  gfx(name)
end

-- mouse + right stick delta
local function look_delta()
  return look()
end

------------------------------------------------------------------ level building

local function build_city()
  -- grid of static pillars, with two streets cut through it
  for i = 0, 9 do
    for j = 0, 9 do
      if i ~= 4 and j ~= 5 then
        local h = 1 + math.random() * 8 + (9 - i) * 0.4
        spawn("cube", {
          name = "pillar", tag = "city",
          x = -31 + i * 2.1, y = h / 2, z = -31 + j * 2.1,
          sx = 1.5, sy = h, sz = 1.5,
          color = hsv(0.55 + (i + j) * 0.025, 0.45, 0.65 + math.random() * 0.3),
          texture = "checker", tile = 2,
          body = "static",
        })
      end
    end
  end
end

local function tree(x, z, s)
  local th = 2.2 * s
  local trunk = spawn("cylinder", {
    name = "tree", tag = "tree", x = x, y = th / 2, z = z,
    sx = 0.45 * s, sy = th, sz = 0.45 * s, color = 0x6b4a2f,
    body = "static",
  })
  -- children inherit the trunk's scale, so divide it back out
  local tsx, tsy = 0.45 * s, th
  local green = hsv(0.27 + math.random() * 0.08, 0.6, 0.45 + math.random() * 0.2)
  spawn("cone", {
    name = "crown", parent = trunk, x = 0, y = (th * 0.5 + 1.2 * s) / tsy, z = 0,
    sx = 2.6 * s / tsx, sy = 2.8 * s / tsy, sz = 2.6 * s / tsx,
    color = green, body = "static",
  })
  spawn("sphere", {
    name = "crown", parent = trunk, x = 0, y = (th * 0.5 + 0.2 * s) / tsy, z = 0,
    sx = 2.2 * s / tsx, sy = 1.6 * s / tsy, sz = 2.2 * s / tsx,
    color = green, body = "static",
  })
end

local function build_trees()
  -- a small forest in one corner plus a line of trees along the east side
  for i = 1, 20 do
    tree(14 + math.random() * 18, 12 + math.random() * 19, 0.8 + math.random() * 0.6)
  end
  for i = 0, 9 do
    tree(31, -28 + i * 3.6, 0.7 + math.random() * 0.4)
  end
end

local function build_pyramid(cx, cz)
  local cols = { 0xe05050, 0xe0a040, 0xe0e060, 0x60c070, 0x5090e0 }
  for l = 0, 4 do
    local n = 5 - l
    for a = 0, n - 1 do
      for b = 0, n - 1 do
        spawn("cube", {
          name = "box", tag = "pyramid",
          x = cx + (a - (n - 1) / 2) * 1.02, y = 0.5 + l * 1.01, z = cz + (b - (n - 1) / 2) * 1.02,
          color = cols[l + 1], texture = "checker", tile = 1,
          body = { kind = "dynamic", mass = 1, friction = 0.7 },
        })
      end
    end
  end
end

local function build_spiral()
  -- 26 steps winding around the tower; a coin floats above every other one
  local r = 3.6
  for i = 0, 25 do
    local a = i * 0.5
    local x, z, y = math.cos(a) * r, math.sin(a) * r, 0.45 + i * 0.42
    spawn("cube", {
      name = "step", tag = "spiral", x = x, y = y, z = z, ry = -math.deg(a),
      sx = 2.2, sy = 0.35, sz = 2.4,
      color = hsv(i / 26, 0.35, 0.95), texture = "grid", tile = 1,
      body = "static",
    })
    if i % 2 == 1 then
      spawn("cylinder", {
        name = "coin", tag = "coin", x = x, y = y + 1.0, z = z, rx = 90,
        sx = 0.75, sy = 0.14, sz = 0.75, color = 0xffcc22, emissive = 0.5,
        body = { kind = "static", sensor = true },
        script = "scripts/coin.lua",
      })
      total = total + 1
    end
  end
end

local function build_lift()
  spawn("cylinder", { name = "lift_base", x = 10, y = 0.1, z = 2, sx = 4, sy = 0.2, sz = 4, color = 0x30343c, body = "static" })
  spawn("cube", {
    name = "lift", x = 10, y = 0.4, z = 2, sx = 3, sy = 0.4, sz = 3,
    color = 0xffa030, texture = "grid", tile = 2, emissive = 0.15,
    body = "kinematic", script = "scripts/mover.lua",
  })
  -- floating stepping stones leading away from the top of the lift
  for i = 0, 15 do
    local a = i * 0.32
    spawn("cube", {
      name = "stone", tag = "stones",
      x = 13 + i * 1.1, y = 6.4 + math.sin(a) * 1.2 + i * 0.15, z = 2 - i * 1.9,
      sx = 1.6, sy = 0.4, sz = 1.6, ry = i * 17,
      color = hsv(0.08 + i * 0.03, 0.55, 0.9),
      body = "static",
    })
  end
end

local function build_orbs()
  for i = 0, 5 do
    local c = hsv(i / 6, 0.7, 1)
    local o = spawn("sphere", {
      name = "orb", tag = "orb", scale = 0.6, color = c, emissive = 1.2, unlit = true,
      light = { color = c, range = 11, intensity = 2.5 },
      script = "scripts/orb.lua",
    })
    o.phase = i * math.pi * 2 / 6
    o.radius = 7.5 + (i % 2) * 2.5
    o.speed = 0.5 + i * 0.08
  end
end

local function build_border()
  -- low coloured wall blocks around the edge of the ground, plus some rocks
  for i = 0, 11 do
    local t = -33 + i * 6
    local h = 1 + (i % 3) * 0.6
    for _, p in ipairs({ { t, -34 }, { t, 34 }, { -34, t }, { 34, t } }) do
      spawn("cube", {
        name = "wall", tag = "wall", x = p[1], y = h / 2, z = p[2],
        sx = 4.5, sy = h, sz = 4.5, color = hsv(0.6 + i * 0.02, 0.2, 0.75),
        texture = "checker", tile = 2, body = "static",
      })
    end
  end
  for i = 1, 40 do
    local a, d = math.random() * math.pi * 2, 12 + math.random() * 18
    local x, z = math.cos(a) * d, math.sin(a) * d
    local lane = math.abs(x) < 6 and z > 4
    if not lane and not (x < -13 and z < -11) and not (x > 13 and z > 10) and math.abs(x) < 30 then
      local s = 0.4 + math.random() * 0.8
      spawn(math.random() < 0.5 and "sphere" or "cube", {
        name = "rock", tag = "rock", x = x, y = s * 0.35, z = z,
        rx = math.random() * 40, ry = math.random() * 360,
        scale = s, color = hsv(0.08, 0.12, 0.4 + math.random() * 0.25),
        body = "static",
      })
    end
  end
  -- glowing posts around the tower base
  for i = 0, 11 do
    local a = i * math.pi / 6
    spawn("cylinder", {
      name = "post", tag = "post", x = math.cos(a) * 6.2, y = 0.6, z = math.sin(a) * 6.2,
      sx = 0.3, sy = 1.2, sz = 0.3, color = hsv(i / 12, 0.5, 1), emissive = 0.8,
      body = "static",
    })
  end
  -- a couple of ramps to play with
  for i = 0, 3 do
    local a = i * math.pi / 2 + math.pi / 4
    spawn("ramp", {
      name = "ramp", x = math.cos(a) * 20, y = 0.75, z = math.sin(a) * 20, ry = -math.deg(a) + 90,
      sx = 3, sy = 1.5, sz = 4, color = 0xc0c8d8, texture = "grid", body = "static",
    })
  end
end

------------------------------------------------------------------ gameplay

local function burst(x, y, z, color, n)
  for i = 1, n do
    local b = spawn("cube", {
      name = "bit", x = x + rnd(0.6) - 0.3, y = y + rnd(0.6), z = z + rnd(0.6) - 0.3,
      scale = 0.18, color = color, emissive = 0.4, body = { kind = "dynamic", mass = 0.1 },
    })
    b:set_vel(rnd(8) - 4, 4 + rnd(5), rnd(8) - 4)
    bits[#bits + 1] = { o = b, t = 2.5 + rnd(1) }
  end
end

function collect_coin(coin)
  if coin.got then return end
  coin.got = true
  score = score + 1
  local x, y, z = coin:world_pos()
  coin.visible = false
  coin.base_y = -1000
  synth("coin")
  burst(x, y, z, 0xffcc22, 8)
  if score >= total then
    flash("ALL " .. total .. " COINS! NICE")
    synth("powerup")
  else
    flash("COIN " .. score .. "/" .. total)
  end
end

local function shoot()
  if shoot_cd > 0 then return end
  shoot_cd = 0.15
  local fx, fy, fz = cam.forward()
  local px, py, pz = player:world_pos()
  local b = spawn("sphere", {
    name = "ball", x = px + fx * 1.2, y = py + 0.8 + fy * 1.2, z = pz + fz * 1.2,
    scale = 0.45, color = hsv(rnd(1), 0.6, 1), emissive = 0.3,
    body = { kind = "dynamic", shape = "sphere", mass = 2, bounce = 0.5 },
  })
  b:set_vel(fx * 30, fy * 30 + 3, fz * 30)
  balls[#balls + 1] = { o = b, t = 8 }
  synth("laser")
  if #balls > MAX_BALLS then
    local old = table.remove(balls, 1)
    if old.o.alive then old.o:destroy() end
  end
end

local function box_rain()
  local px, _, pz = player:world_pos()
  for i = 1, 12 do
    local b = spawn("cube", {
      name = "rainbox", x = px + rnd(14) - 7, y = 14 + rnd(8), z = pz + rnd(14) - 7,
      scale = 0.5 + rnd(0.5), rx = rnd(360), ry = rnd(360),
      color = hsv(rnd(1), 0.55, 0.95), texture = "checker",
      body = { kind = "dynamic", mass = 0.8, bounce = 0.2 },
    })
    bits[#bits + 1] = { o = b, t = 9 + rnd(3) }
  end
  synth("explode")
  flash("BOX RAIN")
end

local function age_list(list, dt)
  for i = #list, 1, -1 do
    local e = list[i]
    e.t = e.t - dt
    if e.t <= 0 or not e.o.alive or e.o.y < -20 then
      if e.o.alive then e.o:destroy() end
      table.remove(list, i)
    end
  end
  while #list > MAX_BITS do
    local e = table.remove(list, 1)
    if e.o.alive then e.o:destroy() end
  end
end

------------------------------------------------------------------ toggles

local function toggle_night()
  night = not night
  if night then set_night() else set_day() end
  flash(night and "NIGHT" or "DAY")
end

local function cycle_palette()
  pal_i = pal_i % #palettes + 1
  palette(palettes[pal_i])
  flash("PALETTE: " .. string.upper(palettes[pal_i]))
end

local function cycle_dither()
  dither_i = dither_i % #dithers + 1
  dither(dithers[dither_i])
  flash("DITHER: " .. dithers[dither_i])
end

local function toggle_look()
  local next_look = style() == "retro" and "modern" or "retro"
  set_look(next_look)
  flash("LOOK: " .. string.upper(next_look))
end

local function cycle_pixel()
  local cur, nxt = pixel(), pixel_sizes[1]
  for _, p in ipairs(pixel_sizes) do
    if p > cur + 0.01 then nxt = p; break end
  end
  pixel(nxt)
  flash("PIXEL SIZE: " .. nxt)
end

local function toggle_scanlines()
  local on = scanlines() < 0.01
  scanlines(on and 0.5 or 0)
  flash(on and "SCANLINES ON" or "SCANLINES OFF")
end

local function toggle_wobble()
  local on = jitter() < 0.01
  jitter(on and 0.6 or 0)
  affine(on and 0.6 or 0)
  flash(on and "WOBBLE ON" or "WOBBLE OFF")
end

local function respawn()
  player:set_pos(SPAWN[1], SPAWN[2], SPAWN[3])
  player:set_vel(0, 0, 0)
  yaw, pitch = 0, -14
end

hud_buttons = {
  { label = "Night", fn = toggle_night },
  { label = "Palette", fn = cycle_palette },
  { label = "Dither", fn = cycle_dither },
  { label = "Look", fn = toggle_look },
  { label = "Rain", fn = box_rain },
  { label = "Help", fn = function() show_help = not show_help end },
}

-- global hooks so tests and the console can drive the demo
demo = {
  night = toggle_night, palette = cycle_palette, dither = cycle_dither, look = toggle_look,
  pixel = cycle_pixel, scanlines = toggle_scanlines, wobble = toggle_wobble,
  shoot = function() shoot_cd = 0; shoot() end, rain = box_rain, respawn = respawn,
  help = function() show_help = not show_help end,
  turn = function(dy, dp) yaw = yaw + (dy or 0); pitch = pitch + (dp or 0) end,
  score = function() return score, total end,
}

------------------------------------------------------------------ game loop

function init()
  math.randomseed(7)
  player = find("player")
  tower = find("tower")
  crystal = find("crystal")
  set_day()
  build_city()
  build_trees()
  build_pyramid(-9, 3)
  build_spiral()
  build_lift()
  build_orbs()
  build_border()
  if crystal then crystal:light(0x8cf2ff, 9, 1.5) end
  flash("COLLECT " .. total .. " COINS ON THE TOWER")
end

local function update_camera(dt)
  if keyp("tab") then lock_mouse(not mouse_locked()) end
  if mouse_locked() or pads() > 0 then
    local dx, dy = look_delta()
    yaw = yaw - dx * 0.15
    pitch = pitch - dy * 0.15
  end
  if key("q") then yaw = yaw + 110 * dt end
  if key("e") then yaw = yaw - 110 * dt end
  if key("pageup") then pitch = pitch + 60 * dt end
  if key("pagedown") then pitch = pitch - 60 * dt end
  local w = wheel()
  if w and w ~= 0 then cam_dist = clamp(cam_dist - w * 0.8, 3, 16) end
  pitch = clamp(pitch, -75, 25)

  local px, py, pz = player:world_pos()
  local ty = py + 0.9
  local yr, pr = math.rad(yaw), math.rad(pitch)
  local dx, dy, dz = -math.sin(yr) * math.cos(pr), math.sin(pr), -math.cos(yr) * math.cos(pr)
  local d = cam_dist
  local hit, hd = raycast(px, ty, pz, -dx, -dy, -dz, cam_dist)
  if hit and hit ~= player and hit.name ~= "visor" and hit.name ~= "ball" then
    d = math.max(1.2, hd - 0.3)
  end
  cam.pos(px - dx * d, ty - dy * d, pz - dz * d)
  cam.look_at(px, ty + 0.8, pz)
end

local function update_player(dt)
  local mx, my = move()
  local yr = math.rad(yaw)
  local fx, fz = -math.sin(yr), -math.cos(yr)
  local rx, rz = math.cos(yr), -math.sin(yr)
  local speed = btn("b") and 11 or 7
  local vx, vz = (fx * my + rx * mx) * speed, (fz * my + rz * mx) * speed
  player:set_vel(vx, nil, vz)
  if math.abs(mx) + math.abs(my) > 0.1 then
    local want = math.deg(math.atan(-vx, -vz))
    local diff = (want - player.ry + 540) % 360 - 180
    player.ry = player.ry + diff * math.min(1, dt * 12)
  end
  if btnp("a") and player:grounded() then
    player:set_vel(nil, 9.5, nil)
    synth("jump")
  end
  local _, py = player:world_pos()
  if py < -10 then
    respawn()
    synth("lose")
    flash("OOPS, RESPAWNED")
  end
end

function update(dt)
  msg_t = math.max(0, msg_t - dt)
  shoot_cd = math.max(0, shoot_cd - dt)

  if crystal then
    crystal.ry = crystal.ry + 40 * dt
    crystal.y = 10.5 + math.sin(time() * 1.5) * 0.3
  end

  update_player(dt)
  update_camera(dt)

  if keyp("f") or btnp("rb") or (mouse_locked() and mbtnp(1)) then shoot() end
  if keyp("r") then box_rain() end
  if keyp("t") then respawn(); flash("RESPAWNED") end
  if keyp("h") then show_help = not show_help end
  if keyp("n") then toggle_night() end
  if keyp("1") then toggle_look() end
  if keyp("2") then cycle_pixel() end
  if keyp("3") then cycle_palette() end
  if keyp("4") then cycle_dither() end
  if keyp("5") then toggle_scanlines() end
  if keyp("6") then toggle_wobble() end

  -- at night the box rain falls on its own every few seconds
  if night then
    rain_t = rain_t + dt
    if rain_t > 6 then rain_t = 0; box_rain() end
  end

  age_list(balls, dt)
  age_list(bits, dt)
end

local help_lines = {
  "WASD  move   SPACE jump",
  "SHIFT run    T respawn",
  "Q/E turn  PGUP/DN tilt",
  "TAB mouse    F  shoot",
  "R box rain   N  night",
  "1 look       2  pixel",
  "3 palette    4  dither",
  "5 scanlines  6  wobble",
  "H hide help",
}

function draw()
  local w, h = screen()
  local bs = text_size()
  -- shrink the HUD text in narrow views (e.g. the editor's play viewport)
  local ts = math.max(6, math.min(bs, flr(w / 24)))

  -- score
  rectfill(4, 4, ts * 7.5, ts * 1.6, { 0, 0, 0, 0.55 })
  circfill(4 + ts * 0.8, 4 + ts * 0.8, ts * 0.4, 0xffcc22)
  text("coins " .. score .. "/" .. total, 4 + ts * 1.5, 4 + ts * 0.3, 0xffffff, ts)
  bar(4, 5 + ts * 1.6, ts * 7.5, 4, total > 0 and score / total or 0, 0xffcc22)

  -- flash message (above the button bar, clear of the help panel)
  local bh = bs * 1.5
  local bw = bs * 4.6
  local gap = 3
  local per_row = math.max(1, math.min(#hud_buttons, flr((w - 8 + gap) / (bw + gap))))
  local rows = ceil(#hud_buttons / per_row)
  if msg_t > 0 then
    local a = math.min(1, msg_t * 2)
    text(msg, w / 2, h - rows * (bh + gap) - ts * 3.6, { 1, 0.9, 0.5, a }, ts, "center")
  end

  -- help panel
  if show_help then
    local lh = ts * 1.15
    local longest = 0
    for _, l in ipairs(help_lines) do longest = math.max(longest, #l) end
    local pw = longest * ts * 0.62 + 8
    local ph = lh * (#help_lines + 1) + 6
    local x0, y0 = 4, 12 + ts * 2.2
    rectfill(x0, y0, pw, ph, { 0.05, 0.06, 0.1, 0.7 })
    rect(x0, y0, pw, ph, 0x8090b0)
    text("TECH DEMO", x0 + 4, y0 + 3, 0xffcc22, ts)
    for i, l in ipairs(help_lines) do
      text(l, x0 + 4, y0 + 3 + i * lh, 0xdde4f0, ts)
    end
  end

  -- clickable buttons, wrapped into rows when the view is narrow
  for i, b in ipairs(hud_buttons) do
    local r, c = (i - 1) // per_row, (i - 1) % per_row
    local n = math.min(per_row, #hud_buttons - r * per_row)
    local x = (w - (n * (bw + gap) - gap)) / 2 + c * (bw + gap)
    local y = h - (rows - r) * (bh + gap) - 2
    local col = (b.label == "Night" and night) and 0x3040a0 or nil
    if button(b.label, x, y, bw, bh, col) then b.fn() end
  end

  if not mouse_locked() then
    text("TAB: mouse look", w / 2, h - rows * (bh + gap) - ts - 4, { 1, 1, 1, 0.7 }, ts, "center")
  end
end
