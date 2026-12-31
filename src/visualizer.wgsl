// Rune element shader. params[0] = effect, track seconds, bass, mean level.
// The auxiliary texture stores linear amplitudes in alpha, independent of colour space.
fn sample_row(x: f32, row: f32) -> f32 {
    return rune_tex0(vec2<f32>((x + 0.5) / 128.0, (row + 0.5) / 14.0)).a;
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
    } else {
        rgb = ridges(uv, fx.y, fx.z, fx.w);
    }
    return rune_from_srgb(vec4<f32>(rgb, 1.0));
}
