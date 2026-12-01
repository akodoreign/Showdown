// Distant effects between the Shadowlands painting and the Kaiu Wall's parapet.
export const KAIU_SIEGE = `
  float streakDistance(vec2 p, vec2 start, vec2 end, out float along) {
    vec2 segment = end - start;
    along = clamp(dot(p - start, segment) / max(dot(segment, segment), 1e-6), 0.0, 1.0);
    return length(p - start - along * segment);
  }
  float glow(float size, float distance) {
    return exp(-distance * distance / (size * size));
  }
  vec2 ashHash(vec2 id) {
    return fract(sin(vec2(dot(id, vec2(31.34, 55.81)), dot(id, vec2(41.72, 19.28)))) * 43758.5453);
  }
  float driftingAsh(vec2 p, float time, float scale, float speed) {
    vec2 falling = p * scale + vec2(-time * speed * 0.22, time * speed);
    vec2 cell = floor(falling);
    vec2 seed = ashHash(cell);
    vec2 flake = fract(falling) - mix(vec2(0.14), vec2(0.86), seed);
    flake.x += 0.07 * sin(time * 0.9 + seed.y * 6.283);
    float radius = mix(0.025, 0.06, seed.x);
    return glow(radius, length(flake * vec2(1.0, 0.72))) * mix(0.26, 0.85, seed.y);
  }
  vec3 siegeLighting(vec2 uv, float t) {
    vec2 p = uv * vec2(2.3, 1.0);
    float ashBand = smoothstep(0.456, 0.57, uv.y) * (1.0 - smoothstep(0.68, 0.79, uv.y));
    float ash = driftingAsh(p, t, 48.0, 1.15) * 0.23 + driftingAsh(p + 1.23, t, 72.0, 1.35) * 0.14;
    vec3 light = vec3(0.38, 0.42, 0.46) * ashBand * ash;

    for (int i = 0; i < 3; i++) {
      float n = float(i);
      float phase = fract((t + n * 2.1) / (5.2 + n * 0.9));
      float travel = phase / 0.62;
      if (travel >= 1.0) continue;
      float dir = (i == 1) ? -1.0 : 1.0;
      float x = 0.17 + travel * 1.96;
      if (dir < 0.0) x = 2.3 - x;
      float y = 0.55 + sin(travel * 3.14159) * (0.19 + 0.028 * n) - travel * 0.045;
      vec2 head = vec2(x, y);
      vec2 tail = head - vec2(dir * 0.22, 0.073 * cos(travel * 3.14159));
      float along;
      float distance = streakDistance(p, tail, head, along);
      float envelope = smoothstep(0.0, 0.12, travel) * (1.0 - smoothstep(0.86, 1.0, travel));
      float tailGlow = glow(0.008 + 0.005 * (1.0 - along), distance) * along * along;
      float center = glow(0.0098, length(p - head));
      float flame = 0.93 + 0.07 * sin(t * 35.0 + n * 9.0);
      light += envelope * flame * (vec3(0.95, 0.16, 0.025) * (tailGlow * 0.52 + 0.4 * glow(0.040, length(p - head)))
                + vec3(1.1, 0.69, 0.20) * center);
    }

    for (int arrow = 0; arrow < 13; arrow++) {
      float n = float(arrow);
      float phase = fract((t + 0.07 * n + 1.65) / 7.4);
      float travel = phase / 0.36;
      if (travel >= 1.0) continue;
      float x = 2.2 - travel * 1.88 + 0.055 * mod(n, 4.0);
      float y = 0.52 + sin(travel * 3.14159) * 0.18 + 0.012 * n;
      vec2 tip = vec2(x, y);
      vec2 fletching = tip + vec2(0.065, -cos(travel * 3.14159) * 0.016);
      float along;
      float distance = streakDistance(p, fletching, tip, along);
      float envelope = smoothstep(0.0, 0.11, travel) * (1.0 - smoothstep(0.88, 1.0, travel));
      float shaft = glow(0.0016, distance) * smoothstep(0.0, 0.25, along);
      light += envelope * vec3(0.41, 0.19, 0.055) * shaft * 0.7;
      light += envelope * vec3(0.97, 0.54, 0.20) * glow(0.0025, length(p - tip)) * 0.6;
    }

    for (int i = 0; i < 2; i++) {
      float n = float(i);
      float age = mod(t + 1.7 + 3.3 * n, 8.7 + 0.7 * n);
      if (age >= 1.25) continue;
      vec2 delta = p - vec2(0.51 + 1.25 * n, 0.57 - 0.025 * n);
      float pulse = smoothstep(0.0, 0.065, age) * exp(-age * 3.8);
      float ring = glow(0.008, abs(length(delta) - age * 0.083)) * (1.0 - smoothstep(0.22, 1.0, age));
      float rays = glow(0.005, abs(delta.x)) * glow(0.039, abs(delta.y))
                   + glow(0.041, abs(delta.x)) * glow(0.004, abs(delta.y));
      light += pulse * (vec3(0.055, 0.85, 0.29) * (0.73 * glow(0.040, length(delta)) + 0.65 * ring)
                + vec3(0.68, 1.0, 0.60) * (0.26 * rays + 0.6 * glow(0.009, length(delta))));
    }
    return light;
  }
`;
