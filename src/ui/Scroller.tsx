import { useLayoutEffect, useRef } from "react";
import type { ComponentProps } from "react";

import styles from "./Scroller.module.css";

/**
 * Something that is scrolled by itself. It fades out at the edge where there is more of it:
 * on a phone, and on many computers, the scroll bar is only there while one scrolls.
 */
export function Scroller({ className = "", children, ...rest }: ComponentProps<"div">) {
  const box = useRef<HTMLDivElement>(null);

  // Written to the element, and not kept as state: it changes with every scroll.
  useLayoutEffect(() => {
    const { current } = box;
    if (current === null) return undefined;
    const look = (): void => {
      const { scrollTop, scrollHeight, clientHeight } = current;
      current.dataset["above"] = String(scrollTop > 1);
      current.dataset["below"] = String(scrollTop + clientHeight < scrollHeight - 1);
    };
    look();
    current.addEventListener("scroll", look, { passive: true });
    // Its own height, and that of what is in it.
    const observer = new ResizeObserver(look);
    observer.observe(current);
    for (const child of current.children) observer.observe(child);
    return () => {
      current.removeEventListener("scroll", look);
      observer.disconnect();
    };
  }, []);

  return (
    <div {...rest} ref={box} className={`${styles.scroller} ${className}`}>
      {children}
    </div>
  );
}
