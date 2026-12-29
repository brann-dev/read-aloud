import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import type { Ref } from "react";

import { Icon } from "../ui/Icon";
import { words } from "../words";
import styles from "./Header.module.css";

/** By then the title at the head of the text is under the header. */
const TITLE_GONE_PX = 90;

type Props = { title: string; ref: Ref<HTMLElement> };

/** Leaving the page stops the voice: the route sees to that, whichever way it is left. */
export function Header({ title, ref }: Props) {
  const scrolled = useScrolledPast(TITLE_GONE_PX);
  return (
    <header ref={ref} className={styles.header}>
      <Link to="/paste">
        <Icon name="left" />
        <span>{words.player.newText}</span>
      </Link>
      {/* A repeat of the heading, for the eye only. */}
      <p className={styles.running} data-shown={scrolled} aria-hidden="true">
        {title}
      </p>
    </header>
  );
}

function useScrolledPast(distance: number): boolean {
  const [past, setPast] = useState(false);
  useEffect(() => {
    const look = (): void => setPast(window.scrollY > distance);
    look();
    window.addEventListener("scroll", look, { passive: true });
    return () => window.removeEventListener("scroll", look);
  }, [distance]);
  return past;
}
