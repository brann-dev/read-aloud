import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";

import { Icon } from "../ui/Icon";
import { words } from "../words";
import styles from "./PageHead.module.css";

/** The line above a page. In a narrow window it holds the way back to the library. */
export function PageHead({ children }: { children?: ReactNode }) {
  return (
    <header className={styles.head}>
      <Link className={`bare-button ${styles.toLibrary}`} to="/library">
        <Icon name="left" />
        {words.library.name}
      </Link>
      {children}
    </header>
  );
}
