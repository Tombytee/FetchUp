import { useEffect, useRef } from "react";

interface Flake { x: number; y: number; r: number; fall: number; phase: number; spin: number; vx: number; vy: number; life: number }

const REACH = 110; // how far the cursor's breeze is felt, in px

/** Click-through snowfall that swirls away from the cursor. */
export default function Snow() {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current!;
    const ctx = canvas.getContext("2d");
    const still = window.matchMedia("(prefers-reduced-motion: reduce)");
    if (!ctx) return;

    let width = 0, height = 0, frame = 0, last = 0;
    let flakes: Flake[] = [];
    const cursor = { x: -999, y: -999, dx: 0 };

    const make = (x: number, y: number, life = Infinity): Flake => ({
      x, y, life,
      r: 1 + Math.random() ** 3 * 3.5,
      fall: 14 + Math.random() * 26,
      phase: Math.random() * Math.PI * 2,
      spin: (Math.random() - 0.5) * 0.8,
      vx: 0, vy: 0,
    });

    const resize = () => {
      const dpr = window.devicePixelRatio || 1;
      width = window.innerWidth;
      height = window.innerHeight;
      canvas.width = width * dpr;
      canvas.height = height * dpr;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      const count = Math.min(90, Math.round((width * height) / 9000));
      flakes = Array.from({ length: count }, () => make(Math.random() * width, Math.random() * height));
    };

    const draw = (f: Flake, time: number) => {
      ctx.globalAlpha = Math.min(1, f.life) * (0.25 + f.r / 9);
      ctx.beginPath();
      if (f.r < 2.8) {
        ctx.arc(f.x, f.y, f.r, 0, Math.PI * 2);
        ctx.fill();
        return;
      }
      for (let arm = 0; arm < 3; arm++) {
        const a = time * f.spin + (arm * Math.PI) / 3;
        const dx = Math.cos(a) * f.r * 1.7, dy = Math.sin(a) * f.r * 1.7;
        ctx.moveTo(f.x - dx, f.y - dy);
        ctx.lineTo(f.x + dx, f.y + dy);
      }
      ctx.stroke();
    };

    const tick = (now: number) => {
      const dt = Math.min(0.05, (now - last) / 1000 || 0);
      last = now;
      ctx.clearRect(0, 0, width, height);
      const color = getComputedStyle(document.documentElement).getPropertyValue("--snow").trim();
      ctx.fillStyle = ctx.strokeStyle = color;
      ctx.lineWidth = 1;

      for (const f of flakes) {
        const dx = f.x - cursor.x, dy = f.y - cursor.y;
        const distance = Math.hypot(dx, dy);
        if (distance < REACH && distance > 0.1) {
          const push = (1 - distance / REACH) * 620 * dt;
          f.vx += (dx / distance) * push + cursor.dx * 0.04;
          f.vy += (dy / distance) * push;
        }
        const drag = Math.pow(0.12, dt);
        f.vx *= drag;
        f.vy *= drag;
        f.x += (f.vx + Math.sin(now / 1400 + f.phase) * 10) * dt;
        f.y += (f.vy + f.fall) * dt;
        f.life -= dt;
        if (f.y > height + 6) { f.y = -6; f.x = Math.random() * width; }
        if (f.x > width + 6) f.x = -6;
        if (f.x < -6) f.x = width + 6;
        draw(f, now / 1000);
      }
      cursor.dx *= 0.8;
      flakes = flakes.filter((f) => f.life > 0);
      frame = requestAnimationFrame(tick);
    };

    const start = () => {
      cancelAnimationFrame(frame);
      ctx.clearRect(0, 0, width, height);
      last = 0;
      if (!still.matches) frame = requestAnimationFrame(tick);
    };
    const move = (e: PointerEvent) => {
      cursor.dx = cursor.x < 0 ? 0 : e.clientX - cursor.x;
      cursor.x = e.clientX;
      cursor.y = e.clientY;
    };
    const leave = () => { cursor.x = cursor.y = -999; };
    const flurry = (e: PointerEvent) => {
      if (flakes.length > 160 || still.matches) return;
      for (let i = 0; i < 10; i++) {
        const f = make(e.clientX, e.clientY, 1.6);
        const a = (i / 10) * Math.PI * 2;
        f.vx = Math.cos(a) * 90;
        f.vy = Math.sin(a) * 90;
        flakes.push(f);
      }
    };

    resize();
    start();
    window.addEventListener("resize", resize);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerdown", flurry);
    document.documentElement.addEventListener("pointerleave", leave);
    still.addEventListener("change", start);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", resize);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerdown", flurry);
      document.documentElement.removeEventListener("pointerleave", leave);
      still.removeEventListener("change", start);
    };
  }, []);

  return <canvas ref={ref} className="snow" aria-hidden="true" />;
}
