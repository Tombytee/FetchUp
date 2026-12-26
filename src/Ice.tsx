// Ice for the Fetch button: it freezes over, shatters on click or Enter, then freezes again.
// The parent remounts it with a new `key`, which restarts the animations.
import type { CSSProperties } from "react";

const SHARDS = [
  [-46, -26, -140], [-22, -34, 90], [4, -38, -60], [30, -32, 160], [50, -18, 80],
  [-50, 20, 120], [-18, 34, -100], [14, 36, 70], [44, 24, -150],
];
const ICICLES = [[8, 7], [19, 12], [31, 6], [58, 9], [72, 13], [86, 7]];

export default function Ice({ cracked }: { cracked: boolean }) {
  return (
    <span className={`ice ${cracked ? "refreeze" : ""}`} aria-hidden="true">
      <span className="frost">
        <svg viewBox="0 0 100 34" preserveAspectRatio="none">
          <path d="M0 0H100V5L93 3 88 8 80 3 71 6 63 2 52 4 44 2 36 7 27 3 17 6 9 3 0 9Z" />
          <path d="M0 34V25L7 30 13 27 22 31 34 29 41 32 55 30 66 32 77 28 84 31 93 26 100 29V34Z" />
        </svg>
      </span>
      {ICICLES.map(([left, height]) => <i key={left} className="icicle" style={{ left: `${left}%`, height }} />)}
      {cracked && SHARDS.map(([x, y, turn], i) => (
        <i key={i} className="shard" style={{ "--x": `${x}px`, "--y": `${y}px`, "--turn": `${turn}deg` } as CSSProperties} />
      ))}
    </span>
  );
}
