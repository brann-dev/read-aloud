const PATHS = {
  play: "M7 4.5v15l12.5-7.5z",
  pause: "M6.75 5h3v14h-3zM14.25 5h3v14h-3z",
  back: "M19 5.5v13L8.5 12zM5 5.5v13",
  forward: "M5 5.5v13L15.5 12zM19 5.5v13",
  left: "M14.5 5 4 12l10.5 7",
} as const;

/** Decoration only: the control it sits in has the name. */
export function Icon({ name }: { name: keyof typeof PATHS }) {
  return (
    <svg className="icon" viewBox="0 0 24 24" aria-hidden="true">
      <path d={PATHS[name]} fill={name === "left" ? "none" : "currentColor"} />
    </svg>
  );
}
