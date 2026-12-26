// Ice on the Fetch button. The drawing lives in ice.ts; this ties it to the button.
import { useEffect, useRef } from "react";
import { mountIce } from "./ice";

/** `strike` goes up on every click or Enter; each step shatters the ice. */
export default function FetchIce({ strike }: { strike: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const ice = useRef<ReturnType<typeof mountIce> | null>(null);

  useEffect(() => {
    ice.current = mountIce(canvas.current!, canvas.current!.parentElement!);
    return () => ice.current?.destroy();
  }, []);
  useEffect(() => {
    if (strike) ice.current?.strike();
  }, [strike]);

  return <canvas ref={canvas} className="ice" aria-hidden="true" />;
}
