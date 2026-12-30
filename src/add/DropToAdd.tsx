import { words } from "../words";
import styles from "./DropToAdd.module.css";

/** Over the whole window while a file is held above it: it can be let go anywhere. */
export function DropToAdd() {
  return (
    <div className={styles.drop}>
      <p className={styles.slot} aria-hidden="true">
        {words.add.dropSlot}
      </p>
      <div className={styles.say}>
        <p className={styles.big}>{words.add.dropAnywhere}</p>
        <p className={styles.kinds}>{words.add.kinds}</p>
      </div>
    </div>
  );
}
