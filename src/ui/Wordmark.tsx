import { words } from "../words";
import styles from "./Wordmark.module.css";

/** The app's name, with the mark of the word being spoken on its second word. */
export function Wordmark() {
  const [first, second] = words.appNameParts;
  return (
    <span className={styles.name}>
      {first} <span className={styles.marked}>{second}</span>
    </span>
  );
}
