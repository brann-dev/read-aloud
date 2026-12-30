import styles from "./PlayingMark.module.css";

/** Three bars that move: a voice is speaking. Words beside it say the same. */
export function PlayingMark() {
  return (
    <span className={styles.bars} aria-hidden="true">
      <i />
      <i />
      <i />
    </span>
  );
}
