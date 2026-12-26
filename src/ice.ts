// Canvas ice for the Fetch button. Frost creeps in from the edges, ferns of crystal grow with it,
// a click or Enter cracks it into glass-like shards that melt as they fall, then it freezes again.
// The frame loop only runs while something is moving, so an idle frozen button costs nothing.

const PAD = { x: 44, top: 30, bottom: 52 };
const RADIUS = 6;
const FREEZE = 2400; // ms
const CRACK = 110; // cracks spread before the pieces let go
const BREAK = 1150;
const SHEEN = 1100;

type Pt = [number, number];
type Segment = { a: Pt; b: Pt; from: number; to: number; width: number; alpha: number };
type Icicle = { x: number; length: number; half: number; delay: number };
type Shard = { poly: Pt[]; c: Pt; vx: number; vy: number; spin: number; flip: number; life: number };
type Plate = {
  w: number; h: number;
  haze: HTMLCanvasElement; pixels: ImageData; alpha: Float32Array; arrive: Float32Array;
  ferns: Segment[]; icicles: Icicle[];
};

const clamp = (v: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));
const ease = (t: number) => 1 - (1 - t) ** 3;

/** Small seeded generator, so the same button always freezes the same way. */
function random(seed: number) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Two octaves of value noise, 0..1. */
function noise(x: number, y: number) {
  const hash = (i: number, j: number) => {
    const v = Math.sin(i * 127.1 + j * 311.7) * 43758.5453;
    return v - Math.floor(v);
  };
  const octave = (px: number, py: number) => {
    const i = Math.floor(px), j = Math.floor(py);
    const u = (px - i) ** 2 * (3 - 2 * (px - i)), v = (py - j) ** 2 * (3 - 2 * (py - j));
    const top = hash(i, j) * (1 - u) + hash(i + 1, j) * u;
    const low = hash(i, j + 1) * (1 - u) + hash(i + 1, j + 1) * u;
    return top * (1 - v) + low * v;
  };
  return octave(x, y) * 0.65 + octave(x * 2.7, y * 2.7) * 0.35;
}

function rounded(g: CanvasRenderingContext2D, w: number, h: number) {
  g.beginPath();
  g.roundRect(0, 0, w, h, RADIUS);
}

/** 0 where the label sits, 1 everywhere else. Keeps the text crisp. */
function clearOfLabel(x: number, y: number, w: number, h: number) {
  const d = Math.hypot((x - w / 2) / (w * 0.4), (y - h / 2) / (h * 0.36));
  return clamp((d - 0.75) / 0.5);
}

function buildPlate(w: number, h: number, dpr: number): Plate {
  const rand = random(7);
  const haze = document.createElement("canvas");
  haze.width = Math.ceil(w * dpr);
  haze.height = Math.ceil(h * dpr);
  const pixels = haze.getContext("2d")!.createImageData(haze.width, haze.height);
  const alpha = new Float32Array(haze.width * haze.height);
  const arrive = new Float32Array(alpha.length);

  for (let j = 0, i = 0; j < haze.height; j++) {
    for (let k = 0; k < haze.width; k++, i++) {
      const x = k / dpr, y = j / dpr;
      const n = noise(x / 7, y / 7);
      const edge = Math.min(x, w - x, y * 1.15, (h - y) * 1.3) + (n - 0.5) * 9;
      const rime = clamp(1 - edge / 11) ** 1.7;
      const grain = noise(x * 1.4, y * 1.4) > 0.7 ? 0.14 : 0;
      alpha[i] = clamp(rime * 0.82 + grain * rime + 0.07) * (0.3 + 0.7 * clearOfLabel(x, y, w, h));
      arrive[i] = clamp(edge / (h / 2)) * 0.7 + n * 0.18;
      const white = clamp(rime + (n - 0.5) * 0.5);
      pixels.data.set([188 + white * 62, 220 + white * 32, 255, 0], i * 4);
    }
  }

  // Ferns: a spine grows inward from the rim and throws side needles at 60 degrees.
  const ferns: Segment[] = [];
  const grow = (start: Pt, angle: number, length: number, from: number, depth: number) => {
    const steps = depth ? 2 : 4;
    let at = start;
    for (let s = 0; s < steps; s++) {
      const bend = angle + (rand() - 0.5) * 0.35;
      const next: Pt = [at[0] + Math.cos(bend) * (length / steps), at[1] + Math.sin(bend) * (length / steps)];
      if (clearOfLabel(next[0], next[1], w, h) < 0.45) return;
      const t = from + s * 0.09;
      ferns.push({ a: at, b: next, from: t, to: t + 0.14, width: depth ? 0.55 : 0.9, alpha: depth ? 0.6 : 0.9 });
      if (!depth) {
        const side = length * 0.42 * (1 - s / (steps + 1));
        grow(next, bend + Math.PI / 3, side, t + 0.08, 1);
        grow(next, bend - Math.PI / 3, side, t + 0.08, 1);
      }
      at = next;
    }
  };
  const around = Math.round((w + h) / 13);
  for (let n = 0; n < around; n++) {
    const along = ((n + rand() * 0.6) / around) * 2 * (w + h);
    const [x, y, inward]: [number, number, number] =
      along < w ? [along, 0, Math.PI / 2]
      : along < w + h ? [w, along - w, Math.PI]
      : along < 2 * w + h ? [2 * w + h - along, h, -Math.PI / 2]
      : [0, 2 * (w + h) - along, 0];
    grow([x, y], inward + (rand() - 0.5) * 1.3, 7 + rand() * 10, rand() * 0.25, 0);
  }

  const icicles = [0.09, 0.16, 0.34, 0.68, 0.83, 0.9].map((at, n) => ({
    x: at * w, length: [7, 12, 5, 6, 14, 8][n], half: [1.8, 2.4, 1.5, 1.6, 2.6, 1.8][n], delay: rand() * 0.14,
  }));
  return { w, h, haze, pixels, alpha, arrive, ferns, icicles };
}

/** The frozen button at growth `p` (0..1), drawn with its top-left corner at the origin. */
function drawPlate(g: CanvasRenderingContext2D, plate: Plate, p: number) {
  const { w, h, haze, pixels, alpha, arrive, ferns, icicles } = plate;
  for (let i = 0; i < alpha.length; i++) {
    pixels.data[i * 4 + 3] = 255 * alpha[i] * clamp((p * 1.15 - arrive[i]) * 5);
  }
  haze.getContext("2d")!.putImageData(pixels, 0, 0);

  g.save();
  rounded(g, w, h);
  g.clip();
  g.drawImage(haze, 0, 0, w, h);
  g.lineCap = "round";
  for (const s of ferns) {
    const t = clamp((p - s.from) / (s.to - s.from));
    if (!t) continue;
    g.strokeStyle = `rgba(244,251,255,${s.alpha})`;
    g.lineWidth = s.width;
    g.beginPath();
    g.moveTo(...s.a);
    g.lineTo(s.a[0] + (s.b[0] - s.a[0]) * t, s.a[1] + (s.b[1] - s.a[1]) * t);
    g.stroke();
  }
  g.restore();

  // Glass rim: bright where light lands on top, cooler underneath.
  const rim = g.createLinearGradient(0, 0, 0, h);
  rim.addColorStop(0, `rgba(255,255,255,${0.95 * p})`);
  rim.addColorStop(0.5, `rgba(190,225,255,${0.4 * p})`);
  rim.addColorStop(1, `rgba(150,205,255,${0.85 * p})`);
  g.strokeStyle = rim;
  g.lineWidth = 1;
  g.beginPath();
  g.roundRect(0.5, 0.5, w - 1, h - 1, RADIUS);
  g.stroke();

  for (const { x, length, half, delay } of icicles) {
    const l = length * ease(clamp((p - 0.6 - delay) / 0.26));
    if (l < 0.5) continue;
    const ice = g.createLinearGradient(0, h, 0, h + l);
    ice.addColorStop(0, "rgba(232,246,255,.95)");
    ice.addColorStop(1, "rgba(150,205,255,.45)");
    g.fillStyle = ice;
    g.beginPath();
    g.moveTo(x - half * 1.5, h - 1);
    g.quadraticCurveTo(x - half * 0.5, h + l * 0.25, x, h + l);
    g.quadraticCurveTo(x + half * 0.6, h + l * 0.25, x + half * 1.5, h - 1);
    g.fill();
    g.strokeStyle = "rgba(255,255,255,.8)";
    g.lineWidth = 0.6;
    g.beginPath();
    g.moveTo(x - half * 0.35, h + 0.5);
    g.lineTo(x - 0.1, h + l * 0.7);
    g.stroke();
  }
}

/** A band of light crossing the ice, with three small glints in its wake. */
function drawSheen(g: CanvasRenderingContext2D, { w, h }: Plate, t: number) {
  const x = -w * 0.35 + ease(t) * w * 1.7;
  const band = g.createLinearGradient(x - 18, 0, x + 18, 10);
  band.addColorStop(0, "rgba(255,255,255,0)");
  band.addColorStop(0.5, `rgba(255,255,255,${0.5 * Math.sin(Math.PI * t)})`);
  band.addColorStop(1, "rgba(255,255,255,0)");
  g.save();
  rounded(g, w, h);
  g.clip();
  g.fillStyle = band;
  g.fillRect(0, 0, w, h);
  g.restore();

  [[0.07, 0.16, 0.2], [0.9, 0.78, 0.55], [0.78, 0.08, 0.7]].forEach(([u, v, at]) => {
    const s = Math.sin(Math.PI * clamp((t - at) / 0.3)) * 4.5;
    if (s <= 0) return;
    const cx = u * w, cy = v * h, k = s * 0.16;
    g.fillStyle = "#fff";
    g.beginPath();
    g.moveTo(cx, cy - s);
    for (const [dx, dy] of [[k, -k], [s, 0], [k, k], [0, s], [-k, k], [-s, 0], [-k, -k]]) g.lineTo(cx + dx, cy + dy);
    g.fill();
  });
}

/** Voronoi cells of the button, packed tighter around the point of impact. */
function fracture(w: number, h: number, [ox, oy]: Pt): Shard[] {
  const rand = random(Math.floor(Math.random() * 1e9));
  const seeds: Pt[] = [];
  for (let n = 0; n < 22; n++) {
    const angle = n * 2.4 + rand();
    const reach = 3 + (n / 22) ** 1.3 * w * 0.75 * (0.6 + rand() * 0.6);
    seeds.push([clamp(ox + Math.cos(angle) * reach, 1, w - 1), clamp(oy + Math.sin(angle) * reach * 0.55, 1, h - 1)]);
  }
  return seeds.flatMap((seed) => {
    let poly: Pt[] = [[0, 0], [w, 0], [w, h], [0, h]];
    for (const other of seeds) {
      if (other === seed) continue;
      const nx = other[0] - seed[0], ny = other[1] - seed[1];
      const limit = (nx * (other[0] + seed[0]) + ny * (other[1] + seed[1])) / 2;
      const side = (p: Pt) => nx * p[0] + ny * p[1] - limit;
      poly = poly.flatMap((a, i) => {
        const b = poly[(i + 1) % poly.length];
        const da = side(a), db = side(b);
        const kept: Pt[] = da <= 0 ? [a] : [];
        if (da < 0 !== db < 0 && da !== db) {
          kept.push([a[0] + ((b[0] - a[0]) * da) / (da - db), a[1] + ((b[1] - a[1]) * da) / (da - db)]);
        }
        return kept;
      });
    }
    if (poly.length < 3) return [];
    const c: Pt = [poly.reduce((s, p) => s + p[0], 0) / poly.length, poly.reduce((s, p) => s + p[1], 0) / poly.length];
    const dx = c[0] - ox, dy = c[1] - oy, far = Math.hypot(dx, dy) || 1;
    const push = 30 + 80 * Math.exp(-far / 40) + rand() * 25;
    return [{
      poly, c,
      vx: (dx / far) * push, vy: (dy / far) * push * 0.7 - 25 - rand() * 35,
      spin: (rand() - 0.5) * 7, flip: 3 + rand() * 7, life: 0.65 + rand() * 0.35,
    }];
  });
}

/** A jagged line: the midpoint is nudged by noise, so shared edges kink the same way. */
function jagged(g: CanvasRenderingContext2D, a: Pt, b: Pt, dx: number) {
  const mx = (a[0] + b[0]) / 2, my = (a[1] + b[1]) / 2;
  g.moveTo(a[0] + dx, a[1] + dx);
  g.lineTo(mx + (noise(mx, my) - 0.5) * 5 + dx, my + (noise(my, mx) - 0.5) * 5 + dx);
  g.lineTo(b[0] + dx, b[1] + dx);
}

/** Cracks racing outward from the impact: fine fractures, fading with distance, plus a few deep splits. */
function drawCracks(g: CanvasRenderingContext2D, shards: Shard[], [ox, oy]: Pt, w: number, h: number, reach: number) {
  g.save();
  rounded(g, w, h);
  g.clip();
  g.beginPath();
  g.arc(ox, oy, reach, 0, Math.PI * 2);
  g.clip();
  for (const [dx, rgb] of [[0.7, "30,22,95"], [0, "255,255,255"]] as const) {
    const fade = g.createRadialGradient(ox, oy, 0, ox, oy, w * 0.8);
    fade.addColorStop(0, `rgba(${rgb},.85)`);
    fade.addColorStop(1, `rgba(${rgb},.12)`);
    g.strokeStyle = fade;
    g.lineWidth = 0.55;
    g.beginPath();
    for (const { poly } of shards) poly.forEach((a, i) => jagged(g, a, poly[(i + 1) % poly.length], dx));
    g.stroke();
    g.lineWidth = 1.1;
    for (let n = 0; n < 5; n++) {
      let at: Pt = [ox, oy];
      let angle = n * 1.26 + noise(ox + n, oy) * 0.9;
      g.beginPath();
      for (let step = 0; step < 4; step++) {
        angle += (noise(n * 9 + step, ox) - 0.5) * 1.1;
        const next: Pt = [at[0] + Math.cos(angle) * w * 0.11, at[1] + Math.sin(angle) * w * 0.075];
        jagged(g, at, next, dx);
        at = next;
      }
      g.stroke();
    }
  }
  g.restore();
}

/** Meltwater: a wet film along the bottom edge and drops that swell, stretch and fall. */
function drawMelt(g: CanvasRenderingContext2D, w: number, h: number, ms: number) {
  const film = Math.sin(Math.PI * clamp(ms / 1000));
  g.fillStyle = `rgba(185,226,255,${0.75 * film})`;
  g.beginPath();
  g.roundRect(5, h - 2.5, w - 10, 2.5, 2);
  g.fill();
  [[0.13, 120], [0.3, 330], [0.52, 210], [0.71, 420], [0.88, 160]].forEach(([u, wait]) => {
    const t = (ms - wait) / 620;
    if (t <= 0 || t >= 1) return;
    const swell = clamp(t / 0.35), fall = clamp((t - 0.35) / 0.65);
    const x = u * w, y = h + swell * 2.5 + fall * fall * 36;
    const r = 1.9 * swell;
    g.save();
    g.globalAlpha = 1 - fall ** 3;
    g.fillStyle = "rgba(160,214,255,.95)";
    g.beginPath();
    g.moveTo(x, y - r * (2 + fall * 2));
    g.quadraticCurveTo(x + r * 1.2, y - r * 0.3, x + r, y + r * 0.2);
    g.arc(x, y + r * 0.2, r, 0, Math.PI);
    g.quadraticCurveTo(x - r * 1.2, y - r * 0.3, x, y - r * (2 + fall * 2));
    g.fill();
    g.fillStyle = "rgba(255,255,255,.9)";
    g.fillRect(x - r * 0.45, y - r * 0.2, 0.7, 1);
    g.restore();
  });
}

/** Pieces tumble under gravity, then round off into falling drops as they melt. */
function drawShards(g: CanvasRenderingContext2D, shards: Shard[], image: HTMLCanvasElement, iw: number, ih: number, ms: number) {
  const sec = ms / 1000;
  for (const s of shards) {
    const t = clamp(ms / ((BREAK - CRACK) * s.life));
    if (t >= 1) continue;
    const x = s.c[0] + s.vx * sec, y = s.c[1] + s.vy * sec + 190 * sec * sec;
    const melt = clamp((t - 0.5) / 0.5);
    g.save();
    g.globalAlpha = 1 - melt * melt;
    g.translate(x, y);
    if (melt < 0.55) {
      g.rotate(s.spin * sec);
      g.scale((0.35 + 0.65 * Math.abs(Math.cos(s.flip * sec))) * (1 - melt * 0.7), 1 - melt * 0.7);
      g.translate(-s.c[0], -s.c[1]);
      g.beginPath();
      s.poly.forEach(([px, py], i) => (i ? g.lineTo(px, py) : g.moveTo(px, py)));
      g.closePath();
      g.fillStyle = `rgba(190,226,255,${0.34 + 0.3 * Math.abs(Math.sin(s.flip * sec))})`;
      g.fill();
      g.strokeStyle = "rgba(255,255,255,.9)";
      g.lineWidth = 0.7;
      g.stroke();
      g.clip();
      g.drawImage(image, 0, 0, iw, ih);
    } else {
      g.fillStyle = "rgba(165,215,255,.95)";
      g.beginPath();
      g.ellipse(0, 0, 1.3, 2.6, 0, 0, Math.PI * 2);
      g.fill();
    }
    g.restore();
  }
}

export function mountIce(canvas: HTMLCanvasElement, button: HTMLElement) {
  const g = canvas.getContext("2d")!;
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  let dpr = 1;
  let plate: Plate | null = null;
  let frame = 0;
  let timer = 0;
  let frozenAt = performance.now(); // when the current freeze began
  let sheenAt = 0;
  let pressed: { at: Pt; time: number } | null = null;
  let broken: { start: number; origin: Pt; shards: Shard[]; image: HTMLCanvasElement; face: HTMLCanvasElement; w: number; h: number } | null = null;

  const draw = (now: number) => {
    frame = 0;
    if (!plate) return;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, canvas.width, canvas.height);
    g.translate(PAD.x, PAD.top);

    const age = now - frozenAt;
    const p = still.matches ? 1 : clamp(age / FREEZE);
    if (p > 0) drawPlate(g, plate, p);
    if (p === 1 && !sheenAt && age < FREEZE + 60) sheenAt = now;
    const sheen = sheenAt ? (now - sheenAt) / SHEEN : 1;
    if (sheen < 1 && p === 1) drawSheen(g, plate, sheen);

    if (broken) {
      const t = now - broken.start;
      g.save();
      g.translate(plate.w - broken.w, 0); // the button grows leftwards while it says "Fetching…"
      if (t < CRACK) {
        g.drawImage(broken.image, -PAD.x, -PAD.top, broken.image.width / dpr, broken.image.height / dpr);
        drawCracks(g, broken.shards, broken.origin, broken.w, broken.h, 8 + (t / CRACK) * broken.w);
      } else {
        drawShards(g, broken.shards, broken.face, broken.w, broken.h, t - CRACK);
        drawMelt(g, broken.w, broken.h, t - CRACK);
      }
      // A quick glint at the point of impact.
      const flash = 1 - t / 220;
      if (flash > 0) {
        const [x, y] = broken.origin;
        const light = g.createRadialGradient(x, y, 0, x, y, 34);
        light.addColorStop(0, `rgba(255,255,255,${0.8 * flash})`);
        light.addColorStop(1, "rgba(255,255,255,0)");
        g.fillStyle = light;
        g.fillRect(x - 34, y - 34, 68, 68);
      }
      g.restore();
      if (t > BREAK) broken = null;
    }

    if (broken || p < 1 || (sheenAt && now - sheenAt < SHEEN)) kick();
    else if (!still.matches) {
      window.clearTimeout(timer);
      timer = window.setTimeout(shine, 6000);
    }
  };
  const kick = () => { frame ||= requestAnimationFrame(draw); };
  const shine = () => {
    const now = performance.now();
    if (!broken && now - frozenAt > FREEZE && (!sheenAt || now - sheenAt > SHEEN)) {
      sheenAt = now;
      kick();
    }
  };

  const resize = () => {
    const w = button.offsetWidth, h = button.offsetHeight;
    if (!w || !h) return; // the page is hidden
    if (plate?.w === w && plate.h === h) return kick();
    dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.style.width = `${w + PAD.x * 2}px`;
    canvas.style.height = `${h + PAD.top + PAD.bottom}px`;
    canvas.width = Math.ceil((w + PAD.x * 2) * dpr);
    canvas.height = Math.ceil((h + PAD.top + PAD.bottom) * dpr);
    plate = buildPlate(w, h, dpr);
    cancelAnimationFrame(frame);
    draw(performance.now());
  };
  const sizes = new ResizeObserver(resize);
  sizes.observe(button, { box: "border-box" });

  const press = (e: PointerEvent) => {
    const box = button.getBoundingClientRect();
    pressed = { at: [e.clientX - box.left, e.clientY - box.top], time: performance.now() };
  };
  button.addEventListener("pointerdown", press);
  button.addEventListener("pointerenter", shine);

  return {
    /** Shatter the ice where it was clicked (or in the middle, for Enter), then refreeze. */
    strike() {
      if (!plate || still.matches) return;
      const now = performance.now();
      const { w, h } = plate;
      const origin: Pt = pressed && now - pressed.time < 1500 ? pressed.at : [w / 2, h / 2];
      pressed = null;
      const image = document.createElement("canvas");
      image.width = canvas.width;
      image.height = canvas.height;
      const copy = image.getContext("2d")!;
      copy.setTransform(dpr, 0, 0, dpr, PAD.x * dpr, PAD.top * dpr);
      drawPlate(copy, plate, Math.max(0.55, clamp((now - frozenAt) / FREEZE)));
      const face = document.createElement("canvas"); // just the button, to texture the shards
      face.width = Math.ceil(w * dpr);
      face.height = Math.ceil(h * dpr);
      face.getContext("2d")!.drawImage(image, PAD.x * dpr, PAD.top * dpr, face.width, face.height, 0, 0, face.width, face.height);
      broken = { start: now, origin, shards: fracture(w, h, origin), image, face, w, h };
      frozenAt = now + BREAK * 0.6;
      sheenAt = 0;
      window.clearTimeout(timer);
      kick();
    },
    destroy() {
      cancelAnimationFrame(frame);
      window.clearTimeout(timer);
      sizes.disconnect();
      button.removeEventListener("pointerdown", press);
      button.removeEventListener("pointerenter", shine);
    },
  };
}
