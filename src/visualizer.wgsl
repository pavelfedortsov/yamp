// Rune element shader. params[0] = effect, track seconds, bass, mean level.
// The auxiliary texture stores linear amplitudes in alpha, independent of colour space.
fn sample_row(x: f32, row: f32) -> f32 {
    return rune_tex0(vec2<f32>((x + 0.5) / 128.0, (row + 0.5) / 22.0)).a;
}

fn band(x: f32) -> f32 {
    return sample_row(clamp(x, 0.0, 1.0) * 31.0, 0.0);
}

fn hash(p: vec2<f32>) -> f32 {
    let a = fract(p * vec2<f32>(0.1031, 0.11369));
    let b = a + dot(a, a.yx + vec2<f32>(19.19));
    return fract((b.x + b.y) * b.x);
}

fn stars(p: vec2<f32>, t: f32) -> f32 {
    let g = p / 12.0;
    let id = floor(g);
    let n = hash(id);
    let d = length(fract(g) - vec2<f32>(0.14 + 0.72 * n, 0.14 + 0.72 * hash(id + vec2<f32>(5.7))));
    return smoothstep(0.54, 0.97, n) * (0.52 + 0.3 * sin(n * 525.0 + t * 1.7))
        * (1.0 - smoothstep(0.0, 0.08, d));
}

fn led_color(y: f32) -> vec3<f32> {
    if (y < 0.40) {
        return mix(vec3<f32>(0.094, 0.66, 0.063), vec3<f32>(0.40, 0.84, 0.10), y * 2.5);
    }
    if (y < 0.58) {
        return mix(vec3<f32>(0.40, 0.84, 0.10), vec3<f32>(0.87, 0.85, 0.12), (y - 0.4) / 0.18);
    }
    return mix(vec3<f32>(0.87, 0.85, 0.12), vec3<f32>(0.98, 0.14, 0.045), (y - 0.58) / 0.42);
}

fn classic(uv: vec2<f32>) -> vec3<f32> {
    let rows = select(10.0, 24.0, u_rune.size.y > 80.0);
    let grid = vec2<f32>(uv.x * 32.0, (1.0 - uv.y) * rows);
    let cell = floor(grid);
    let level = round(sample_row(cell.x, 0.0) * rows);
    let peak = round(sample_row(cell.x, 12.0) * rows);
    let gap = abs(fract(grid) - vec2<f32>(0.5));
    let tile = (1.0 - smoothstep(0.355, 0.42, gap.x)) * (1.0 - smoothstep(0.32, 0.43, gap.y));
    let base = vec3<f32>(0.01, 0.017, 0.036);
    let led = led_color((cell.y + 0.5) / rows);
    var paint = vec3<f32>(0.044, 0.078, 0.127);
    if (cell.y < level) {
        paint = led * (1.05 - 0.17 * gap.y);
    } else if (cell.y + 1.0 == peak && peak > level + 1.0) {
        paint = mix(led, vec3<f32>(1.0, 0.96, 0.7), 0.56);
    }
    return mix(base, paint, tile) + led * 0.08 * exp(-abs(grid.y - level)) * step(1.0, level);
}

// Two curtains fold over one another. The spectrum controls their height and
// brightness; a broken reflection below the horizon moves with the track.
fn aurora(uv: vec2<f32>, t: f32, bass: f32, energy: f32) -> vec3<f32> {
    let reflection = max(0.0, uv.y - 0.76);
    let ripple = sin(uv.y * 150.0 + t * 2.3) + sin(uv.y * 267.0 - t * 1.8);
    let x = uv.x + ripple * reflection * 0.08;
    let y = uv.y - reflection * 2.6;
    var c = vec3<f32>(0.014, 0.026, 0.083) + vec3<f32>(0.045, 0.055, 0.13) * y;
    c += vec3<f32>(0.76, 0.90, 1.0) * stars(uv * u_rune.size, t);
    for (var i = 0; i < 2; i = i + 1) {
        let k = f32(i);
        let u = x + k * 0.38 + 0.06 * sin(7.5 * x + t * 0.63 + k * 2.2);
        let a = band(abs(x * 2.0 - 1.0));
        let phase = u * 10.0 + sin(4.0 * u - 0.63 * t) + 0.61 * t;
        let bottom = 0.49 + k * 0.14 + 0.093 * sin(phase) + 0.038 * sin(phase * 2.6)
            + 0.078 * sin(x * 6.0 - 0.82 * t) - 0.095 * a;
        let dy = bottom - y;
        let curtain = exp(-abs(dy) * select(40.0, 5.0 - 2.4 * a, dy > 0.0));
        let threads = 0.72 + 0.12 * sin(u * 196.0 + sin(u * 27.0 + t) * 11.0)
            + 0.11 * sin(phase * 47.0) + 0.05 * sin(u * 1140.0);
        let teal = vec3<f32>(0.05, 0.98, 0.69);
        let violet = vec3<f32>(0.54, 0.22, 0.95);
        let tint = mix(teal, violet, smoothstep(-0.4, 1.0, dy * 2.0 + 0.55 * sin(phase * 0.54 + k)));
        c += tint * curtain * threads * (0.13 + 0.78 * a + 0.48 * energy);
        c += vec3<f32>(0.41, 0.84, 1.0) * exp(-abs(dy) * 110.0) * (0.09 + 0.46 * bass);
    }
    if (reflection > 0.0) {
        c *= (0.45 + 0.15 * ripple) * (1.0 - reflection * 2.5);
    }
    return c;
}

fn prism(uv: vec2<f32>, t: f32, energy: f32) -> vec3<f32> {
    let coord = abs(uv.x - 0.5) * 64.0;
    let f = floor(coord) / 31.0;
    let a = band(f);
    let y = abs(2.0 * uv.y - 1.0);
    let gap = abs(fract(coord) - 0.5);
    let bar = 1.0 - smoothstep(0.30, 0.41, gap);
    let tip = 1.0 - smoothstep(0.0, 0.036, abs(y - a * 0.96));
    let fill = 1.0 - smoothstep(0.0, 0.019, y - a * 0.96);
    let palette = vec3<f32>(0.57) + 0.43 * cos(vec3<f32>(0.0, 2.08, 4.18)
        + vec3<f32>(f * 4.8 + 0.42 * sin(t * 0.58) - 1.2));
    let bloom = exp(-4.6 * abs(y - a * 0.73)) * a;
    var c = vec3<f32>(0.025, 0.019, 0.064) + palette * (0.28 * bloom + 0.11 * energy);
    c += palette * bar * fill * (0.79 + 0.23 * y) + vec3<f32>(0.44) * bar * tip * a;
    return c + vec3<f32>(0.96, 0.81, 1.0) * exp(-y * 49.0) * energy;
}

fn orbit(uv: vec2<f32>, t: f32, bass: f32, energy: f32) -> vec3<f32> {
    let p = (uv - vec2<f32>(0.5)) * u_rune.size / u_rune.size.y;
    let r = length(p);
    let angle = atan2(p.y, p.x) + 3.141593;
    let phase = angle + t * 0.22;
    let planet = 0.15 + 0.055 * bass;
    let d = r - planet;
    let sector = phase * 14.005635;
    let a = band(abs(fract((floor(sector) + 0.5) / 88.0) * 2.0 - 1.0));
    let halo = vec3<f32>(1.0, 0.48, 0.12);
    let ice = vec3<f32>(0.20, 0.70, 1.0);
    let tint = mix(halo, ice, smoothstep(-0.4, 0.4, sin(phase * 2.0)));
    var c = vec3<f32>(0.016, 0.022, 0.069);
    c += stars(uv * u_rune.size, t) * vec3<f32>(0.73, 0.86, 1.0);
    // Two arms carry the spectrum to the edges of the narrow LCD.
    let wing = abs(p.x) - planet;
    let wing_f = clamp(wing / (0.5 * u_rune.size.x / u_rune.size.y - planet), 0.0, 1.0);
    let arm = abs(p.y - 0.056 * sin(11.0 * wing_f - t * 1.6) * wing_f);
    let strength = band(wing_f);
    let beam = exp(-arm * (12.0 - 7.0 * strength)) * smoothstep(0.0, 0.23, wing);
    c += mix(ice, halo, uv.x) * (beam * (0.16 + 0.44 * strength)
        + exp(-arm * 90.0) * strength * smoothstep(0.1, 0.34, wing));
    if (d < 0.0) {
        c = vec3<f32>(0.012, 0.014, 0.044) + tint * exp(d * 29.0) * 0.42;
    } else {
        let ray = (1.0 - smoothstep(0.23, 0.42, abs(fract(sector) - 0.5)))
            * (1.0 - smoothstep(0.0, 0.012, d - 0.25 * a)) * smoothstep(0.008, 0.025, d);
        c += tint * (exp(-d * 10.0) * (0.27 + energy) + ray * 0.84);
        let dust = abs(d - 0.238 - 0.021 * sin(phase * 3.0));
        c += tint * exp(-dust * 200.0) * (0.21 + 0.18 * cos(phase * 22.0));
    }
    return c + (0.38 * tint + vec3<f32>(0.74)) * exp(-abs(d) * 138.0);
}

fn scope(uv: vec2<f32>, energy: f32) -> vec3<f32> {
    let grid = abs(fract(uv * vec2<f32>(16.0, 6.0) + vec2<f32>(0.5)) - vec2<f32>(0.5));
    let lines = 1.0 - smoothstep(0.0, 0.038, min(grid.x, grid.y));
    let axis = 1.0 - smoothstep(0.0, 0.018, abs(uv.y - 0.5));
    var c = vec3<f32>(0.009, 0.054, 0.061) + vec3<f32>(0.036, 0.16, 0.15) * (lines + axis);
    let x = uv.x * 127.0;
    let y = sample_row(x, 13.0) * 0.92 + 0.04;
    let dist = abs(uv.y - y);
    let width = max(fwidth(uv.y - y), 1.0 / u_rune.pixel_size.y);
    let trace = 1.0 - smoothstep(0.18, 1.4, dist / width);
    let glow = exp(-dist * 17.0) * (0.22 + 0.38 * energy) + 0.33 * exp(-dist / (width * 2.5));
    c += vec3<f32>(0.02, 0.92, 0.63) * glow + vec3<f32>(0.66, 1.0, 0.88) * trace;
    return c * (0.95 + 0.05 * sin(uv.y * u_rune.size.y * 3.141593));
}

// Back-to-front layers of real spectrum history under a striped sunset.
fn ridges(uv: vec2<f32>, t: f32, bass: f32, energy: f32) -> vec3<f32> {
    let p = (uv - vec2<f32>(0.5, 0.34)) * u_rune.size / u_rune.size.y;
    let r = length(p);
    var c = mix(vec3<f32>(0.031, 0.026, 0.117), vec3<f32>(0.68, 0.14, 0.32), uv.y);
    c += stars(uv * u_rune.size, t) * vec3<f32>(0.98, 0.83, 1.0);
    c += vec3<f32>(0.87, 0.22, 0.045) * exp(-r * 3.9) * (0.4 + bass);
    let sun = 0.19 + 0.033 * bass;
    if (r < sun && fract(uv.y * 19.0) > max(0.0, uv.y - 0.18) * 1.7) {
        c = mix(vec3<f32>(1.0, 0.94, 0.49), vec3<f32>(1.0, 0.19, 0.32), smoothstep(0.13, 0.55, uv.y));
    }
    for (var i = 0; i < 12; i = i + 1) {
        let z = f32(i) / 11.0;
        let x = (uv.x - 0.5) * (1.0 - z * 0.39) + 0.5 + 0.035 * sin(z * 4.5 + t * 0.66);
        let height = sample_row(clamp(x, 0.0, 1.0) * 31.0, 11.0 - f32(i));
        let h = 0.59 + z * 0.55 - (0.17 + 0.23 * abs(uv.x * 2.0 - 1.0)) * height
            + 0.024 * sin(16.0 * x + z * 6.0 + t * 0.54);
        let d = uv.y - h;
        let tint = mix(vec3<f32>(1.0, 0.29, 0.40), vec3<f32>(0.15, 0.77, 1.0), z);
        let line = 1.0 - smoothstep(0.0, max(0.008, 1.5 / u_rune.pixel_size.y), abs(d));
        if (d > 0.0) {
            c = vec3<f32>(0.066, 0.023, 0.15) * (1.0 - z * 0.68);
        }
        c += tint * (line * (0.53 + 0.36 * energy) + 0.27 * exp(-abs(d) * 47.0));
    }
    return c;
}

// Polar spark trails: only the nearest ray in each shell needs shading.
fn fireworks(p: vec2<f32>, clock: f32, power: f32, tint: vec3<f32>, px: f32) -> vec3<f32> {
    let age = fract(clock);
    let q = p - vec2<f32>(0.0, age * age * 0.21);
    let r = length(q);
    let sector = (atan2(q.y, q.x + 0.00001) + 3.141593) * 4.456338;
    let seed = hash(vec2<f32>(floor(sector), floor(clock)));
    let radius = (0.18 + 0.17 * seed) * (1.0 - exp(-4.2 * age));
    let trail = radius - r;
    let width = max(px, 0.003);
    let dist = length(vec2<f32>((fract(sector) - 0.5) * r * 0.2244, min(trail, 0.0)));
    let spark = exp(-dist / width) * exp(-max(trail, 0.0) * 15.0);
    let glitter = 0.72 + 0.28 * sin(seed * 71.0 + r * 193.0 - age * 17.0);
    return (tint * (spark * glitter * 2.5 + 0.26 * exp(-r * 7.0))
        + vec3<f32>(0.9) * spark * exp(-abs(trail) * 105.0))
        * (0.24 + 1.65 * power) * smoothstep(0.0, 0.1, age) * (1.0 - smoothstep(0.47, 1.0, age));
}

fn noel(uv: vec2<f32>, t: f32, bass: f32, energy: f32) -> vec3<f32> {
    let p = (uv - vec2<f32>(0.5, 0.0)) * u_rune.size / u_rune.size.y;
    let px = 1.0 / u_rune.pixel_size.y;
    let gold = vec3<f32>(1.0, 0.63, 0.17);
    let ice = vec3<f32>(0.54, 0.86, 1.0);
    var c = mix(vec3<f32>(0.017, 0.027, 0.12), vec3<f32>(0.19, 0.48, 0.69), p.y * p.y);
    c += ice * stars(uv * u_rune.size, t);
    // Repeat across extra-wide LCDs, with independent colours and offsets.
    let cell = floor(p.x);
    let side = fract(p.x) - 0.5;
    let clock = t * 0.48 + 0.39 + cell * 0.31;
    let center = vec2<f32>(0.18 * (hash(vec2<f32>(cell, floor(clock))) - 0.5), 0.32);
    let hue = mix(vec3<f32>(1.0, 0.15, 0.31), gold, fract(cell * 0.5) * 2.0);
    c += fireworks(vec2<f32>(side, p.y) - center, clock, band(fract(cell * 0.43 + 0.3)), hue, px)
        * (1.0 - smoothstep(0.39, 0.5, abs(side)));
    let blue = p.x - 0.28;
    let blue_clock = t * 0.48 + 0.89 + floor(blue) * 0.31;
    let local = fract(blue) - 0.5;
    c += fireworks(vec2<f32>(local, p.y - 0.42), blue_clock, energy, ice, px)
        * (1.0 - smoothstep(0.36, 0.5, abs(local)));

    // Each pine in the foreground is a frequency meter.
    let snowline = 0.88 + 0.04 * cos(5.0 * p.x) + 0.017 * sin(13.0 * p.x);
    for (var i = 0; i < 2; i = i + 1) {
        let z = f32(i);
        let col = uv.x * (51.0 - 19.0 * z);
        let id = floor(col);
        let a = band(id / 31.0);
        let h = mix(0.16 + 0.25 * hash(vec2<f32>(id, 4.0)), 0.08 + 0.39 * a, z);
        let y = (p.y - snowline + h) / h;
        let edge = abs(fract(col) - 0.5) - 0.34 * y - 0.1 * fract(y * 4.0);
        if (y > 0.0 && edge < 0.0) {
            c = mix(vec3<f32>(0.12, 0.26, 0.43), vec3<f32>(0.02, 0.09, 0.19), z);
            c += ice * (1.0 - smoothstep(0.0, 0.07, -edge)) * (0.16 + z * a);
        }
        let tip = length(vec2<f32>((fract(col) - 0.5) * u_rune.size.x / (32.0 * u_rune.size.y), y * h));
        c += z * a * ice * (exp(-tip * 44.0) + exp(-tip * 160.0));
    }
    if (p.y > snowline) {
        c = ice * (0.53 + 0.41 * exp((snowline - p.y) * 35.0));
        c += gold * exp(-abs(p.x) * 5.0) * (0.22 + 0.32 * energy);
    }

    // Four overlapping boughs, scalloped snow caps and strings of FFT-driven bulbs.
    let x = abs(p.x);
    if (x < 0.036 && p.y > 0.78 && p.y < 0.942) {
        c = vec3<f32>(0.21, 0.11, 0.09) + gold * 0.16 * (1.0 - x / 0.036);
    }
    for (var j = 0; j < 4; j = j + 1) {
        let k = 3.0 - f32(j);
        let w = 0.115 + 0.061 * k;
        let y = (p.y - 0.14 - k * 0.128) / (0.24 + k * 0.047);
        let u = x / w;
        let hem = 1.0 - 0.13 * u * u + 0.022 * cos(p.x * 149.0);
        let d = max(u * 0.88 - y, y - hem);
        if (d < 0.0) {
            c = vec3<f32>(0.015, 0.20, 0.20) + vec3<f32>(0.01, 0.29, 0.19) * y;
            c += ice * (1.0 - smoothstep(0.0, 0.09, -d)) * 0.75;
        }
        let last = floor(w * 0.79 / 0.052 + 0.5 * k) - 0.5 * k;
        let slot = clamp(round(p.x / 0.052 + 0.5 * k) - 0.5 * k, -last, last);
        let bx = slot * 0.052;
        let power = band(fract(slot * 0.137 + k * 0.31));
        let wire = 0.83 - 0.19 * u * u;
        let bulb = length(vec2<f32>(p.x - bx, (y - wire) * (0.24 + k * 0.047)));
        let tint = mix(gold, vec3<f32>(1.0, 0.06, 0.17), step(0.5, fract(slot * 0.5 + k * 0.25)));
        let light = (1.0 - smoothstep(0.012, 0.027, abs(p.x - bx))) * (0.29 + power * 1.36);
        c += (tint * exp(-bulb * 54.0) * 1.75 + vec3<f32>(0.87) * (1.0 - smoothstep(0.005, 0.014 + px, bulb))) * light;
    }
    let star = p - vec2<f32>(0.0, 0.123);
    let angle = atan2(star.x, -star.y + 0.00001);
    let ray = abs(fract(angle * 0.795775 + 0.5) - 0.5);
    let r = length(star);
    let edge = (0.065 + bass * 0.025) / (1.0 + 3.0 * ray);
    c += gold * exp(-r * 15.0) * (0.6 + bass * 1.4);
    c += vec3<f32>(1.0, 0.86, 0.38) * (1.0 - smoothstep(edge, edge + px, r));
    for (var l = 0; l < 2; l = l + 1) {
        let z = f32(l);
        let drift = vec2<f32>(0.05 * sin(t * 0.85 + z * 3.0), -t * (0.10 + z * 0.11));
        let g = (p + drift) * (10.0 - z * 4.0);
        let id = floor(g);
        let seed = hash(id);
        let offset = vec2<f32>(seed, hash(id + vec2<f32>(7.1))) * 0.74 + vec2<f32>(0.13);
        let flake = length(fract(g) - offset);
        c += vec3<f32>(0.88, 0.96, 1.0) * (1.0 - smoothstep(0.008, 0.048 + px * 4.0, flake)) * (0.18 + 0.8 * seed);
    }
    return c;
}

// Cubic Player inspired displays. Each lane keeps its colour across modes.
fn lane_color(i: f32) -> vec3<f32> {
    return 0.59 + 0.41 * cos(vec3<f32>(3.6, 1.5, -0.6) + vec3<f32>(i * 0.73));
}

fn spin(v: vec3<f32>, a: f32, b: f32) -> vec3<f32> {
    let x = cos(a) * v.x + sin(a) * v.z;
    let z = -sin(a) * v.x + cos(a) * v.z;
    return vec3<f32>(x, cos(b) * v.y - sin(b) * z, sin(b) * v.y + cos(b) * z);
}

// Würfel was an animation slot. Here the animation is a rotating spectrum cube.
fn cubic(uv: vec2<f32>, t: f32, bass: f32, energy: f32) -> vec3<f32> {
    let p = (uv - vec2<f32>(0.5)) * u_rune.size / u_rune.size.y;
    let px = 1.0 / u_rune.pixel_size.y;
    let blue = vec3<f32>(0.05, 0.44, 1.0);
    let pink = vec3<f32>(0.97, 0.12, 0.54);
    let tint = mix(blue, pink, smoothstep(-0.88, 0.88, p.x));
    var c = vec3<f32>(0.012, 0.014, 0.061) + tint * exp(-length(p) * 3.6) * (0.45 + energy);
    c += stars(uv * u_rune.size, t) * vec3<f32>(0.65, 0.88, 1.0);
    // VGA perspective floor and a bank of meters on the horizon.
    let x = abs(uv.x - 0.5) * 64.0;
    let a = band(floor(x) / 31.0);
    let h = 0.18 - p.y;
    let tile = abs(fract(vec2<f32>(x, h * 42.0)) - vec2<f32>(0.5));
    let bar = (1.0 - smoothstep(0.28, 0.46, tile.x)) * (1.0 - smoothstep(0.28, 0.5, tile.y));
    c += tint * bar * (1.0 - smoothstep(0.0, 0.02, abs(h) - 0.49 * a)) * select(0.18, 0.92, h > 0.0);
    if (h < 0.0) {
        let grid = abs(fract(vec2<f32>(p.x * 2.8, 0.88) / (0.06 - h) + vec2<f32>(0.0, t * 1.1)) - vec2<f32>(0.5));
        c += tint * smoothstep(0.426, 0.5, max(grid.x, grid.y)) * 0.32;
    }
    c += tint * exp(-abs(h) * 98.0) * 0.6;
    // Intersect an orthographic view ray with the cube in object space.
    let yaw = t * 0.58;
    let tilt = 0.54 + 0.28 * sin(t * 0.33);
    let scale = 0.218 + 0.052 * bass;
    let origin = spin(vec3<f32>(p.x, p.y + 0.025, -1.0), yaw, tilt);
    let dir = spin(vec3<f32>(0.0, 0.0, 1.0), yaw, tilt);
    let inv = vec3<f32>(1.0) / select(dir, vec3<f32>(0.00001), abs(dir) < vec3<f32>(0.00001));
    let near = -origin * inv - abs(inv) * scale;
    let far = -origin * inv + abs(inv) * scale;
    let hit = max(near.x, max(near.y, near.z));
    if (hit < min(far.x, min(far.y, far.z))) {
        let q = (origin + dir * hit) / scale;
        var face = q.xy;
        var light = vec3<f32>(0.12, 0.93, 1.0);
        if (hit == near.x) {
            face = q.zy;
            light = vec3<f32>(1.0, 0.24, 0.58);
        } else if (hit == near.y) {
            face = q.xz;
            light = vec3<f32>(1.0, 0.72, 0.23);
        }
        let cells = (face + vec2<f32>(1.0)) * select(6.0, 3.0, u_rune.size.y < 80.0);
        let f = abs(fract(cells) - vec2<f32>(0.5));
        let edge = 1.0 - max(abs(face.x), abs(face.y));
        let level = band(0.5 + 0.5 * (face.x - (fract(cells.x) - 0.5) / select(6.0, 3.0, u_rune.size.y < 80.0)));
        let power = smoothstep(0.0, 0.1, level - 0.5 + 0.5 * face.y);
        let led = 1.0 - smoothstep(0.32, 0.46, max(f.x, f.y));
        c = light * (0.075 + led * (0.12 + power * 0.82) + 0.38 * exp(-edge * 9.0));
        c += vec3<f32>(0.8) * (1.0 - smoothstep(0.008, 0.025 + px / scale, edge));
    }
    return c;
}

// Eight persistent peak lanes above a seven-octave keyboard.
fn note_dots(uv: vec2<f32>) -> vec3<f32> {
    let key = uv.x * 84.0;
    let note = floor(key) - 12.0 * floor(key / 12.0);
    let black = note == 1.0 || note == 3.0 || note == 6.0 || note == 8.0 || note == 10.0;
    let grid = vec3<f32>(0.12, 0.19, 0.35);
    let y = uv.y * 9.0;
    if (y >= 8.0) {
        var ivory = vec3<f32>(0.64, 0.74, 0.85) * (1.0 - (y - 8.0) * 0.43);
        if (black && y < 8.63) { ivory = vec3<f32>(0.042, 0.067, 0.135); }
        for (var j = 0; j < 8; j = j + 1) {
            let k = f32(j);
            let pos = floor(sample_row(32.0 + k * 2.0, 0.0) * 84.0);
            let amp = sample_row(33.0 + k * 2.0, 0.0);
            if (pos == floor(key) && amp > 0.0) { ivory = lane_color(k) * (0.65 + amp); }
        }
        return ivory * (0.38 + 0.62 * smoothstep(0.0, 0.15, fract(key)));
    }
    let lane = floor(y);
    let color = lane_color(lane);
    let octave = fract(key / 12.0);
    var c = vec3<f32>(0.016, 0.03, 0.085) + grid * select(0.17, 0.0, black);
    c += grid * (0.52 * step(octave, 0.015) + 0.37 * step(fract(y), 0.052));
    c += color * 0.14 * exp(-abs(fract(y) - 0.5) * 12.0);
    let ratio = u_rune.size.x / u_rune.size.y;
    for (var i = 0; i < 12; i = i + 1) {
        let age = 11.0 - f32(i);
        let pos = (floor(sample_row(32.0 + lane * 2.0, age) * 84.0) + 0.5) / 84.0;
        let amp = sample_row(33.0 + lane * 2.0, age);
        let q = vec2<f32>((uv.x - pos) * 9.0 * ratio, fract(y) - 0.5);
        let r = length(q);
        let radius = (0.13 + 0.29 * amp) * exp(-age * 0.085);
        let spec = exp(-length(q + vec2<f32>(0.11, 0.12)) * 9.0);
        let ball = color * (1.2 - 0.56 * q.y - r * 0.65) + vec3<f32>(spec);
        let fade = exp(-0.24 * age) * smoothstep(0.02, 0.2, amp);
        c += color * exp(-r * 3.0) * fade * 0.42;
        c = mix(c, ball, fade * (1.0 - smoothstep(radius - 0.06, radius + 0.04, r)));
    }
    return c;
}

// Low to high, left to right. Compact LCD uses a single strip.
fn channel_bank(uv: vec2<f32>, polar: bool) -> vec3<f32> {
    let cols = select(4.0, 8.0, u_rune.size.x > u_rune.size.y * 4.0);
    let dims = vec2<f32>(cols, 8.0 / cols);
    let id = floor(uv * dims);
    let lane = id.x + id.y * cols;
    let cell = fract(uv * dims);
    let size = u_rune.size / dims;
    let p = (cell - vec2<f32>(0.5)) * size / min(size.x, size.y);
    let ink = lane_color(lane);
    let pixel = max(dims.x / u_rune.pixel_size.x, dims.y / u_rune.pixel_size.y);
    let grid = abs(fract(p * 8.0 + vec2<f32>(0.5)) - vec2<f32>(0.5));
    let lines = 1.0 - smoothstep(0.0, max(0.023, pixel * 6.0), min(grid.x, grid.y));
    let rim = min(min(cell.x, 1.0-cell.x), min(cell.y, 1.0-cell.y));
    var c = vec3<f32>(0.009, 0.019, 0.054) + ink * (0.036 + 0.078 * lines);
    c += ink * 0.37 * (1.0 - smoothstep(0.0, pixel, abs(rim - 0.025)));
    // Measure transverse distance in screen pixels so steep segments stay connected.
    var distance = 100.0;
    if (polar) {
        let r = length(p);
        let angle = atan2(p.y, p.x + 0.00001) / 6.283185 + 0.5;
        c += ink * 0.23 * (1.0 - smoothstep(0.0, pixel, abs(r - 0.42)));
        for (var i = 0; i < 2; i = i + 1) {
            let offset = 64.0 + f32(i) * 32.0;
            let mag = sample_row(offset + min(angle * 32.0, 31.0), 14.0 + lane);
            let start = sample_row(offset, 14.0 + lane);
            let radius = mix(mag, start, smoothstep(0.91, 1.0, angle)) * 0.44;
            let d = r - radius;
            distance = min(distance, abs(d) / max(pixel, fwidth(d)));
        }
    } else {
        let wave = mix(0.5, sample_row(clamp((cell.x - 0.04) / 0.92, 0.0, 1.0) * 63.0, 14.0 + lane), u_rune.params[1].x);
        let d = p.y - (wave - 0.5) * 0.88;
        distance = abs(d) / max(pixel, fwidth(d));
    }
    let width = max(1.0, 0.0026 / pixel);
    let trace = 1.0 - smoothstep(width * 0.26, width * 1.26, distance);
    c += (ink * (0.83 * trace + 0.6 * exp(-distance * max(pixel * 34.0, 0.13))) + vec3<f32>(0.38 * trace))
        * smoothstep(0.026, 0.049, rim);
    return c;
}

@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let fx = u_rune.params[0];
    var rgb: vec3<f32>;
    if (fx.x < 0.5) {
        rgb = classic(uv);
    } else if (fx.x < 1.5) {
        rgb = aurora(uv, fx.y, fx.z, fx.w);
    } else if (fx.x < 2.5) {
        rgb = prism(uv, fx.y, fx.w);
    } else if (fx.x < 3.5) {
        rgb = orbit(uv, fx.y, fx.z, fx.w);
    } else if (fx.x < 4.5) {
        rgb = scope(uv, fx.w);
    } else if (fx.x < 5.5) {
        rgb = ridges(uv, fx.y, fx.z, fx.w);
    } else if (fx.x < 6.5) {
        rgb = cubic(uv, fx.y, fx.z, fx.w);
    } else if (fx.x < 7.5) {
        rgb = note_dots(uv);
    } else if (fx.x < 8.5) {
        rgb = channel_bank(uv, false);
    } else if (fx.x < 9.5) {
        rgb = channel_bank(uv, true);
    } else {
        rgb = noel(uv, fx.y, fx.z, fx.w);
    }
    return rune_from_srgb(vec4<f32>(rgb, 1.0));
}
