import { Fragment } from "react";

/** The title of something in the library. One that is an address may be broken at its parts. */
export function Title({ children }: { children: string }) {
  if (!children.includes("://")) return children;
  const parts = children.split(/([/?&]+)/);
  return parts.map((part, index) => (
    <Fragment key={index}>
      {part}
      {/* After a separator, and never inside a name. */}
      {index % 2 === 1 && <wbr />}
    </Fragment>
  ));
}
