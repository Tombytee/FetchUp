const PATHS = {
  gear: "M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7ZM10.3 3h3.4l.5 2.4 1.7 1 2.3-.8 1.7 3-1.8 1.6v2l1.8 1.6-1.7 3-2.3-.8-1.7 1-.5 2.4h-3.4l-.5-2.4-1.7-1-2.3.8-1.7-3 1.8-1.6v-2L4.1 8.6l1.7-3 2.3.8 1.7-1Z",
  repo: "M6 3h13v15H7a2 2 0 0 0-1 3.7A2.5 2.5 0 0 1 4 19V5a2 2 0 0 1 2-2ZM7 18v3h12v-3M9 7h6",
  clipboard: "M9 4h6v3H9ZM9 5H6v16h12V5h-3M9 12h6M9 16h6",
  close: "M6 6l12 12M18 6 6 18",
  play: "M8 5l11 7-11 7Z",
  clock: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18ZM12 7v5l3.5 2",
  bolt: "M13 2 5 13.5h6L10 22l9-12h-6Z",
  eye: "M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6S2 12 2 12ZM12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5Z",
  arrow: "M4 12h15M13 6l6 6-6 6",
  box: "M12 2.5 20.5 7v10L12 21.5 3.5 17V7ZM3.5 7l8.5 4.5L20.5 7M12 11.5v10",
  laptop: "M5 5h14v10H5ZM2 19h20",
  link: "M10 14a4 4 0 0 0 5.7 0l3-3A4 4 0 0 0 13 5.3l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3A4 4 0 0 0 11 18.7l1-1",
  download: "M12 3v12M7 10.5l5 5 5-5M5 20h14",
  refresh: "M19.5 9A8 8 0 0 0 5 8M4.5 15A8 8 0 0 0 19 16M5 3.5V8h4.5M19 20.5V16h-4.5",
  check: "M5 12.5l4.5 4.5L19 7.5",
  snow: "M12 2v20M3.3 7l17.4 10M20.7 7 3.3 17M9.5 3.5 12 6l2.5-2.5M9.5 20.5 12 18l2.5 2.5M3 10.5 6.4 9.6 5.5 6.2M21 13.5l-3.4.9.9 3.4M3 13.5l3.4.9-.9 3.4M21 10.5l-3.4-.9.9-3.4",
  user: "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM4 21c0-4 3.6-6 8-6s8 2 8 6",
  code: "M8 7l-5 5 5 5M16 7l5 5-5 5",
  camera: "M4 8h3.5L9 5.500h6L16.5 8H20v11H4ZM12 10.5a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z",
  at: "M12 8.500a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7ZM15.500 8.500V13a2.500 2.500 0 0 0 5 0v-1a8.500 8.500 0 1 0-3.500 6.900",
  chat: "M4 5h16v11H11l-5 4v-4H4Z",
  alert: "M12 6v8M12 18v.1",
} as const;

export type IconName = keyof typeof PATHS;
const SOLID: IconName[] = ["play", "bolt"];

export default function Icon({ name }: { name: IconName }) {
  return (
    <svg className="icon" viewBox="0 0 24 24" aria-hidden="true" fill={SOLID.includes(name) ? "currentColor" : "none"}
      stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
      <path d={PATHS[name]} />
    </svg>
  );
}
