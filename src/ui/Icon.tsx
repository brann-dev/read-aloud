/** Shapes that are filled, on a field of 24 by 24. */
const FILLED = {
  play: "M7.5 4.6v14.8a.9.9 0 0 0 1.4.8l11-7.4a.95.95 0 0 0 0-1.6l-11-7.4a.9.9 0 0 0-1.4.8z",
  pause:
    "M7 4.5h2.4a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1v-13a1 1 0 0 1 1-1zM14.6 4.5H17a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-2.4a1 1 0 0 1-1-1v-13a1 1 0 0 1 1-1z",
  more: "M12 3.6a1.9 1.9 0 1 1 0 3.8 1.9 1.9 0 0 1 0-3.8zM12 10.1a1.9 1.9 0 1 1 0 3.8 1.9 1.9 0 0 1 0-3.8zM12 16.6a1.9 1.9 0 1 1 0 3.8 1.9 1.9 0 0 1 0-3.8z",
} as const;

/** Shapes that are drawn with a line. */
const DRAWN = {
  left: "M14.5 5.5 8 12l6.5 6.5",
  right: "M9.5 5.5 16 12l-6.5 6.5",
  down: "M6 9.5l6 6 6-6",
  back: "M10.5 5 3.5 12l7 7M4 12h17",
  forward: "M13.5 5l7 7-7 7M20 12H3",
  again: "M5.2 9.5A7.5 7.5 0 1 1 4.5 13M5 4.5v5h5",
  plus: "M12 5v14M5 12h14",
  check: "M5 12.5 10 17.5 19.5 7",
  close: "M6 6l12 12M18 6 6 18",
} as const;

export type IconName = keyof typeof FILLED | keyof typeof DRAWN;

/** Decoration only: the control it sits in has the name. */
export function Icon({ name }: { name: IconName }) {
  return (
    <svg className="icon" viewBox="0 0 24 24" aria-hidden="true">
      {name in FILLED ? (
        <path d={FILLED[name as keyof typeof FILLED]} fill="currentColor" stroke="none" />
      ) : (
        <path d={DRAWN[name as keyof typeof DRAWN]} fill="none" />
      )}
    </svg>
  );
}

/** Something went wrong here. The words beside it say what. */
export function AlertIcon() {
  return (
    <svg className="icon alert-icon" viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="10" fill="currentColor" stroke="none" />
      <path d="M12 6.8v6.4M12 16.9v.1" fill="none" stroke="var(--on-alert)" />
    </svg>
  );
}
