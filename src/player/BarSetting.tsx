import type { ComponentProps } from "react";

import { Pop } from "../ui/Pop";
import styles from "./Bar.module.css";

type Props = {
  name: string;
  /** What is chosen now, or undefined while that is not known. */
  value: string | undefined;
  /** For a list of short words. */
  small?: boolean;
  children: ComponentProps<typeof Pop>["children"];
};

/** Something that can be set in the player: what it is now, on a button that opens the choice. */
export function BarSetting({ name, value, small = false, children }: Props) {
  return (
    <Pop
      title={name}
      opens="above"
      small={small}
      buttonClass={styles.option}
      button={
        <>
          <span className={styles.value}>{value}</span> <span className={styles.name}>{name}</span>
        </>
      }
    >
      {children}
    </Pop>
  );
}
