/**
 * Project-owned GLSL for the vessel effects. No third-party shader code.
 *
 * Units: positions arrive in the vessel's own 100 x 140 viewBox, y down.
 * `uView` is (x0, y0, width, height) of the rectangle being rendered, and
 * `uPx` the number of pixels per unit.
 */

const HEAD = `#version 300 es
precision highp float;
precision highp int;
`;

const NOISE = `
float hash21(vec2 p){ p = fract(p * vec2(123.34, 345.45)); p += dot(p, p + 34.345); return fract(p.x * p.y); }
vec2 hash22(vec2 p){ float n = hash21(p); return vec2(n, hash21(p + n + 7.13)); }
float vnoise(vec2 p){
  vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash21(i), hash21(i + vec2(1,0)), f.x), mix(hash21(i + vec2(0,1)), hash21(i + vec2(1,1)), f.x), f.y);
}
float fbm(vec2 p){
  float s = 0.0, a = 0.5;
  for (int i = 0; i < 4; i++) { s += a * vnoise(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p + 3.1; a *= 0.5; }
  return s;
}
`;

const PLACE = `
uniform vec4 uView;
vec4 place(vec2 p){ return vec4((p.x - uView.x) / uView.z * 2.0 - 1.0, 1.0 - (p.y - uView.y) / uView.w * 2.0, 0.0, 1.0); }
`;

/** One quad per bubble, for both the cell pass and the density pass. */
export const FOAM_VERTEX = `${HEAD}${PLACE}
layout(location=0) in vec2 aCorner;
layout(location=1) in vec4 aBubble; // x, y, r, tag
layout(location=2) in float aLump;
uniform float uGrow;
out vec2 vOff; flat out vec4 vCell; flat out float vLump;
void main(){
  float reach = aBubble.z * uGrow;
  vOff = aCorner * reach; vCell = aBubble; vLump = aLump;
  gl_Position = place(aBubble.xy + vOff);
}`;

/**
 * The power diagram, by depth test. Each bubble is drawn with its power
 * distance |p-c|^2 - r^2 as depth, so the bubble left standing at a pixel
 * is the one whose cell that pixel is in: a weighted Voronoi diagram, which
 * is the geometry of a packed foam's cells, at the cost of drawing discs.
 */
export const FOAM_CELL_FRAGMENT = `${HEAD}
in vec2 vOff; flat in vec4 vCell;
layout(location=0) out vec4 oCell;  // centre - pixel (units), r, tag
void main(){
  float d2 = dot(vOff, vOff), r = vCell.z;
  if (d2 > r * r * 2.9) discard;
  // Bounded and monotonic: a large swollen cell must not saturate the
  // depth buffer and win (or lose) just because of its draw order.
  float power = d2 - r * r;
  gl_FragDepth = 0.5 + 0.5 * power / (12.0 + abs(power));
  oCell = vec4(-vOff, r, vCell.w);
}`;

/** A soft splat per bubble: thickness and billow, blurred by construction. */
export const FOAM_DENSITY_FRAGMENT = `${HEAD}
in vec2 vOff; flat in vec4 vCell; flat in float vLump;
layout(location=0) out vec4 oDensity;
void main(){
  float s = vCell.z * 1.7;
  float w = exp(-dot(vOff, vOff) / (2.0 * s * s)) * 0.175;
  oDensity = vec4(w, w * vLump, 0.0, 1.0);
}`;

export const SCREEN_VERTEX = `${HEAD}
layout(location=0) in vec2 aCorner;
void main(){ gl_Position = vec4(aCorner, 0.0, 1.0); }`;

/** Reference index of an aqueous soap film for visible light. */
export const FILM_INDEX = 1.333;

export const FOAM_SHADE_FRAGMENT = `${HEAD}${NOISE}
uniform highp sampler2D uCell, uDensity;
uniform vec4 uView; uniform vec2 uSize; uniform vec2 uTexScale; uniform float uPx;
uniform vec3 uTint; uniform float uAge; uniform vec3 uShade; uniform float uBench;
uniform vec3 uFilmPhase;
const float FILM_N = ${FILM_INDEX};
out vec4 oColour;
const vec3 L = vec3(-0.46, -0.66, 0.60);

vec2 density(vec2 frag){
  // The next glass can be smaller than the shared texture. Outside its
  // active viewport there is air, even at a clamped texture boundary.
  if (any(lessThan(frag, vec2(0))) || any(greaterThanEqual(frag, uSize))) return vec2(0);
  return textureLod(uDensity, frag / uSize * uTexScale, 0.0).rg;
}

void main(){
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec2 frag = gl_FragCoord.xy;
  vec2 world = vec2(uView.x + frag.x / uPx, uView.y + (uSize.y - frag.y) / uPx);
  vec4 cell = texelFetch(uCell, p, 0);
  vec2 dens = density(frag);
  float benchDistance = abs(world.y - uBench);
  // Spills can leave most of the bounding rectangle empty. Only denser
  // gaps and the narrow contact shadow below the foam need shading.
  if (cell.z <= 0.0 && dens.x <= 0.42 && benchDistance >= 3.2) discard;

  // The mass as a whole: a billowed relief lit from the upper left, with
  // hollows darkened. The gradient step is a few bubbles wide.
  float g = 2.6 * uPx;
  vec2 dl = density(frag - vec2(g, 0)), dr = density(frag + vec2(g, 0));
  vec2 du = density(frag + vec2(0, g)), dd = density(frag - vec2(0, g));
  #define RELIEF(d) (min(d.x, 1.0) * 2.4 + (d.x > 0.01 ? d.y / d.x : 0.0) * 3.4)
  float here = RELIEF(dens);
  vec2 slope = vec2(RELIEF(dr) - RELIEF(dl), RELIEF(dd) - RELIEF(du)) * 0.42;
  // A second, broader normal rounds the column and the hanging folds.
  // Measure just the mass at this scale so small film glints do not move
  // the apparent light source. Both scales use the same density pass.
  float span = 8.0 * uPx;
  vec2 sides = vec2(density(frag + vec2(span, 0)).x - density(frag - vec2(span, 0)).x,
                    density(frag - vec2(0, span)).x - density(frag + vec2(0, span)).x);
  slope += clamp(sides, -1.0, 1.0) * 0.78;
  vec3 N = normalize(vec3(-slope, 1.0));
  float broad = clamp(dot(N, L) * 0.5 + 0.5, 0.0, 1.0);
  float hollow = smoothstep(-0.2, 1.5, (RELIEF(dl) + RELIEF(dr) + RELIEF(du) + RELIEF(dd)) * 0.25 - here);

  // Multiple scattering whitens the liquid's own colour; it never adds one.
  float thickness = smoothstep(0.15, 1.05, dens.x);
  vec3 body = mix(uTint, vec3(1.0), mix(0.26, 0.56, thickness));
  vec3 lit = mix(body, vec3(1.0), 0.12);
  // The room's shade is cool; over a coloured foam it would turn it another
  // colour, so it goes neutral as the engine's tint gets stronger.
  float strength = max(uTint.r, max(uTint.g, uTint.b)) - min(uTint.r, min(uTint.g, uTint.b));
  vec3 dim = body * mix(uShade, vec3(dot(uShade, vec3(0.30, 0.59, 0.11))), min(1.0, strength * 3.0));
  vec3 mass = mix(dim, lit, smoothstep(0.22, 0.96, broad - hollow * 0.28));

  if (cell.z <= 0.0) {
    // A gap between drawn bubbles inside the mass shows deeper foam; a gap
    // outside it is air. Soft contact shade where foam lies on the bench.
    float a = smoothstep(0.42, 0.62, dens.x);
    vec3 deep = mass * 0.82;
    float contact = uBench > 0.0 ? (1.0 - smoothstep(0.0, 3.2, benchDistance))
      * smoothstep(0.02, 0.45, density(frag + vec2(0, 1.6 * uPx)).x) * 0.26 * (1.0 - a) : 0.0;
    oColour = vec4(deep * a, a + contact);
    if (oColour.a < 0.004) discard;
    return;
  }

  float r0 = cell.z; vec2 c0 = cell.xy;
  float px = r0 * uPx;                       // cell radius on screen
  vec2 rel = -c0 / r0;
  float d = length(rel);
  // A soft free surface even if all the nearby samples found a cell. In
  // packed regions the density pass closes the gaps between round discs.
  float cover = max(smoothstep(0.42, 0.62, dens.x), 1.0 - smoothstep(-0.55, 0.55, (d - 1.0) * px));
  if (cover < 0.004) discard;
  // On the bench a cell is often only two pixels across. Keep the
  // scattering and dome shading, but resolve seams only when they fit.
  float detail = smoothstep(1.6, 4.5, px);
  float edge = r0; vec2 tilt = vec2(0.0);
  float spin = cell.w * 6.2831;
  for (int k = 0; k < 14 && detail > 0.0; k++) {
    float a = spin + float(k) * 2.39996;
    float reach = r0 * (0.55 + 0.95 * fract(float(k) * 0.618 + cell.w));
    ivec2 step_ = ivec2(round(vec2(cos(a), sin(a)) * reach * uPx));
    ivec2 q = p + step_;
    if (any(lessThan(q, ivec2(0))) || any(greaterThanEqual(q, ivec2(uSize)))) continue;
    vec4 other = texelFetch(uCell, q, 0);
    vec2 go = vec2(step_.x, -step_.y) / uPx;
    if (other.z <= 0.0) continue;
    vec2 c1 = other.xy + go, between = c1 - c0;
    float D = length(between);
    if (D < 0.22 * r0) continue;
    float wall = (dot(c1, c1) - other.z * other.z - dot(c0, c0) + r0 * r0) / (2.0 * D);
    if (wall < edge) edge = wall;
    tilt += between / D * exp(-max(0.0, wall) * 3.4 / r0);
  }
  edge = max(0.0, edge);

  // Each cell is a small dome pressed flat against its neighbours.
  vec2 bend = rel * 0.62 + tilt * (0.25 * detail) + N.xy * 0.25;
  vec3 n = normalize(vec3(bend, 0.62));
  float diffuse = clamp(dot(n, L) * 0.5 + 0.5, 0.0, 1.0);

  // Films: a Plateau border is a wet, scattering channel, so it reads as a
  // light seam with a thin shaded line where the film turns away.
  float wet = mix(1.0, 0.45, uAge);
  float seamWidth = r0 * mix(0.055, 0.14, wet);
  float seam = 1.0 - smoothstep(seamWidth * 0.35, seamWidth + 0.7 / uPx, edge);
  float shadeLine = smoothstep(seamWidth * 0.8, seamWidth * 1.7, edge) * (1.0 - smoothstep(seamWidth * 1.7, seamWidth * 4.2, edge));

  // Through a large dry cell the next layer of foam is visible. Anchor
  // the pattern to the cell so it travels with the head as the neck fills.
  float clear = smoothstep(0.85, 2.3, r0) * mix(0.55, 1.0, uAge);
  float behind = 0.5;
  if (detail > 0.0 && clear > 0.0) {
    vec2 deepAt = rel * 0.85 + cell.w * 37.0;
    vec2 di = floor(deepAt), df = fract(deepAt); float d1 = 9.0, d2 = 9.0;
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
      vec2 o = vec2(x, y); float dist = length(o + hash22(di + o) - df);
      if (dist < d1) { d2 = d1; d1 = dist; } else if (dist < d2) d2 = dist;
    }
    behind = smoothstep(0.02, 0.22, d2 - d1);
  }

  float tone = mix(0.94 + (cell.w - 0.5) * 0.10, 0.70 + 0.35 * diffuse, smoothstep(0.65, 2.4, px));
  vec3 film = mass * tone;
  film *= 1.0 - 0.18 * clear * detail * (0.25 + 0.75 * behind);
  film *= 1.0 - 0.13 * shadeLine * detail;
  film = mix(film, lit, seam * 0.44 * detail);
  // A free cell rounds over at the rim. A packed wall flattens the
  // dome. Snell's law shortens the interference path at grazing angles.
  // Cell tags and gravity move the bands with the fluid, even on replay.
  float capCos = sqrt(max(0.0, 1.0 - dot(rel, rel)));
  float cosI = mix(n.z, capCos, (1.0 - seam) * (1.0 - 0.6 * thickness));
  float cosT = sqrt(1.0 - (1.0 - cosI * cosI) / (FILM_N * FILM_N));
  float depthScale = 1.0 + 0.16 * clamp(rel.y, -1.0, 1.0) + 0.20 * (cell.w - 0.5);
  // One reflection changes phase on entering the higher-index film.
  vec3 reflected = 0.5 - 0.5 * cos(uFilmPhase * (depthScale * cosT));
  float fresnel = 0.02 + 0.98 * pow(max(0.0, 1.0 - cosI), 5.0);
  float rim = smoothstep(0.35, 0.95, d) * clear * detail * (1.0 - seam);
  // Restrict interference to resolved film edges. Suppress colour over
  // strongly dyed foam and keep the engine's bulk colour unchanged.
  float chroma = 1.0 - smoothstep(0.1, 0.55, strength);
  vec3 spectral = reflected - vec3(dot(reflected, vec3(0.30, 0.59, 0.11)));
  film += rim * (0.08 * chroma * spectral + 0.14 * fresnel);

  // Glints: the window, small and hard, and its image through the bubble.
  vec2 hi = n.xy - normalize(L + vec3(0,0,1)).xy;
  float glint = 1.0 - smoothstep(0.04, 0.21 + 0.50 / px, length(hi * vec2(1.0, 1.25)));
  float back = (1.0 - smoothstep(0.0, 0.34, abs(d - 0.64))) * smoothstep(0.20, 1.0, dot(rel / max(d, 1e-3), vec2(0.56, 0.83)));
  film += (glint * 0.32 + back * (0.08 + 0.13 * clear)) * smoothstep(0.75, 3.2, px);
  film *= 1.0 - 0.14 * (1.0 - thickness) * smoothstep(0.62, 1.0, d);
  oColour = vec4(clamp(film, 0.0, 1.0) * cover, cover);
}`;

/** Everything that is not foam: one sprite shader, eight looks. */
export const SPRITE_VERTEX = `${HEAD}${PLACE}
layout(location=0) in vec2 aCorner;
layout(location=1) in vec4 aPlace;  // x, y, half-size, rotation
layout(location=2) in vec4 aColour; // rgb, alpha
layout(location=3) in vec4 aKind;   // kind, seed, life 0-1, aspect
out vec2 vUv; flat out vec4 vColour; flat out vec4 vKind; flat out float vSize;
void main(){
  vUv = aCorner; vColour = aColour; vKind = aKind; vSize = aPlace.z;
  vec2 q = aCorner * aPlace.z * vec2(aKind.w, 1.0);
  float c = cos(aPlace.w), s = sin(aPlace.w);
  gl_Position = place(aPlace.xy + vec2(c * q.x - s * q.y, s * q.x + c * q.y));
}`;

export const SPRITE_FRAGMENT = `${HEAD}${NOISE}
in vec2 vUv; flat in vec4 vColour; flat in vec4 vKind; flat in float vSize;
uniform float uPx; uniform float uTime; uniform vec3 uVapourLit, uVapourDim;
out vec4 oColour;
void put(vec3 c, float a){ if (a < 0.004) discard; oColour = vec4(clamp(c, 0.0, 1.0) * a, a); }
void main(){
  int kind = int(vKind.x + 0.5);
  float d = length(vUv), aa = 1.2 / max(1.0, vSize * uPx);
  float seed = vKind.y, life = vKind.z;
  if (kind == 0) {
    // A gas bubble in liquid: total reflection darkens the limb, the light
    // comes back focused on the far side, and the window glints on the near.
    if (d > 1.0) discard;
    // At bench scale the entire radius might be one pixel. Filter the
    // reflected band over that pixel instead of cutting it away with a
    // second broad fade. Larger bubbles resolve an arc on the far side.
    float cover = 1.0 - smoothstep(1.0 - aa * 0.65, 1.0 + aa * 0.25, d);
    float limb = smoothstep(0.71 - aa * 0.55, 0.95 + aa * 0.20, d);
    vec2 u = vUv / max(d, 1e-3);
    float far = (1.0 - smoothstep(0.04, 0.17 + aa * 0.25, abs(d - 0.62)))
              * smoothstep(0.1, 0.95, dot(u, vec2(0.56, 0.83)));
    float glint = 1.0 - smoothstep(0.07, 0.24 + aa * 0.21, length((vUv - vec2(-0.34, -0.39)) * vec2(1.0, 1.25)));
    // In a dark liquid the same limb is the bright thing: it carries light
    // the liquid behind it has already absorbed.
    float bright = dot(vColour.rgb, vec3(0.30, 0.59, 0.11));
    vec3 dark = mix(mix(vColour.rgb, vec3(1.0), 0.52), vColour.rgb * vec3(0.30, 0.40, 0.46), smoothstep(0.30, 0.62, bright));
    float resolved = smoothstep(0.8, 3.2, vSize * uPx);
    float reflection = mix(0.48 + 0.32 * limb, limb, resolved);
    vec3 c = mix(vColour.rgb * 1.02 + 0.10, dark, reflection);
    float a = 0.14 + 0.64 * reflection;
    c = mix(c, vec3(1.0), clamp(far * 0.75 + glint, 0.0, 1.0));
    a = max(a, clamp(far * 0.55 + glint * 0.95, 0.0, 1.0));
    put(c, a * cover * vColour.a);
  } else if (kind == 1) {
    // A crystal flake: facetted outline, one lit and one shaded side.
    float ang = atan(vUv.y, vUv.x);
    float edge = 0.72 + 0.20 * cos(ang * (3.0 + floor(seed * 3.0)) + seed * 40.0) + 0.08 * cos(ang * 7.0 + seed * 11.0);
    float cover = 1.0 - smoothstep(edge - aa * 1.4, edge, d);
    float side = clamp(0.5 - dot(vUv, vec2(0.46, 0.66)) * 0.75, 0.0, 1.0);
    put(vColour.rgb * mix(0.62, 1.12, side) + 0.10 * side, cover * vColour.a);
  } else if (kind == 2) {
    // A droplet in air.
    float cover = 1.0 - smoothstep(1.0 - aa * 1.5, 1.0, d);
    float glint = 1.0 - smoothstep(0.12, 0.34, length(vUv - vec2(-0.34, -0.40)));
    vec3 c = vColour.rgb * mix(1.05, 0.55, smoothstep(0.3, 1.0, d));
    put(mix(c, vec3(1.0), glint), cover * vColour.a);
  } else if (kind == 3) {
    // A shard of glass: a hard triangle, clear in the body, bright at the cut.
    vec2 q = vUv; float skew = (seed - 0.5) * 0.9;
    float e1 = q.y + 0.72, e2 = 0.62 - q.y - (q.x - skew * 0.5) * 1.5, e3 = 0.62 - q.y + (q.x - skew * 0.5) * 1.7;
    float e = min(e1, min(e2 * 0.6, e3 * 0.55));
    float cover = smoothstep(0.0, aa * 1.4, e);
    float cut = 1.0 - smoothstep(0.04, 0.17, e);
    float flash = pow(0.5 + 0.5 * sin(life * 60.0 + seed * 20.0), 8.0);
    put(mix(vColour.rgb, vec3(1.0), clamp(cut * 0.6 + flash * 0.8, 0.0, 1.0)), cover * (0.34 + 0.5 * cut + 0.4 * flash) * vColour.a);
  } else if (kind == 4) {
    // Vapour: a puff of noise, eroded as it ages, lit from the upper left.
    if (d > 1.0) discard;
    vec2 q = vUv * 1.05 + vec2(seed * 31.0, seed * 17.0 + uTime * 0.13);
    vec2 warp = vec2(fbm(q * 1.3 + uTime * 0.10), fbm(q * 1.3 - 4.7 - uTime * 0.07)) - 0.47;
    float n = fbm(q + 1.5 * warp);
    float round_ = pow(max(0.0, 1.0 - d * d), 1.6);
    float body = smoothstep(0.10 + 0.22 * life, 0.86, n * 0.58 + round_ * 0.52);
    float light = clamp(0.80 - dot(vUv, vec2(0.40, 0.58)) * 0.40 + (n - 0.47) * 0.9, 0.0, 1.0);
    put(mix(uVapourDim, uVapourLit, light) * vColour.rgb, body * smoothstep(0.0, 0.5, round_) * vColour.a);
  } else if (kind == 5) {
    // The ring a bubble leaves where it broke the surface.
    float ring = 1.0 - smoothstep(0.0, 0.16 + aa, abs(d - 0.84));
    put(vColour.rgb, ring * vColour.a);
  } else if (kind == 6) {
    // Flash and pressure front of a failed vessel.
    float offset = (d - life * 0.95) * 13.0;
    float front = exp(-offset * offset) * (1.0 - life);
    float core = exp(-d * d * (5.0 + life * 60.0)) * (1.0 - smoothstep(0.0, 0.35, life));
    put(mix(vColour.rgb, vec3(1.0), 0.65), clamp(front * 0.55 + core, 0.0, 1.0) * vColour.a);
  } else {
    // Flame. uv.y runs from the tongue (-1) to the base (+1).
    float y = (1.0 - vUv.y) * 0.5, t = uTime;
    float sway = (vnoise(vec2(t * 1.7, seed * 9.0)) - 0.5) * 0.55 * y * y;
    float lick = (fbm(vec2(vUv.x * 1.7 + seed * 5.0, y * 2.2 - t * 2.5)) - 0.47) * 1.15 * smoothstep(0.05, 0.75, y);
    float x = vUv.x + sway + lick * 0.62;
    float girth = 0.86 * pow(smoothstep(-0.10, 0.34, y), 0.9) * pow(max(0.0, 1.0 - y), 0.80) + 0.012;
    float tear = fbm(vec2(vUv.x * 3.2, y * 3.1 - t * 3.3) + seed);
    float f = 1.0 - abs(x) / girth;
    f -= smoothstep(0.38, 1.0, y) * (tear * 1.35 - 0.16);
    float body = smoothstep(0.0, 0.34, f);
    float core = smoothstep(0.30, 0.95, f) * (1.0 - smoothstep(0.30, 0.86, y)) * (1.0 - 0.75 * life);
    float hollow = smoothstep(0.55, 1.0, f) * (1.0 - smoothstep(0.02, 0.24, y));
    vec3 outer = vColour.rgb;
    vec3 inner = mix(outer, vec3(1.0, 0.97, 0.82), 0.78);
    vec3 c = mix(outer * vec3(0.98, 0.86, 0.86), outer, smoothstep(0.05, 0.5, f));
    c = mix(c, inner, core);
    c = mix(c, vec3(0.24, 0.45, 0.98), (1.0 - smoothstep(0.0, 0.17, y)) * 0.75);
    float a = body * mix(0.92, 0.38, smoothstep(0.55, 1.0, y)) * smoothstep(0.0, 0.13, y);
    a *= 1.0 - 0.45 * hollow;
    float halo = exp(-dot(vUv * vec2(1.25, 1.0) + vec2(0, -0.12), vUv * vec2(1.25, 1.0) + vec2(0, -0.12)) * 3.4) * 0.16;
    a = max(a, halo);
    put(c, a * vColour.a);
  }
}`;
