import { words } from "../words";
import { TEXT_SIZES, textSize } from "./textSize";
import styles from "./TextSizes.module.css";

/** Four letters in the four sizes. Each shows what it does. */
export function TextSizes() {
  const chosen = textSize.use();
  return (
    <div className={styles.sizes} role="group" aria-label={words.settings.textSize}>
      {TEXT_SIZES.map((size) => (
        <button
          key={size}
          className={styles.size}
          type="button"
          data-size={size}
          aria-label={words.settings.textSizes[size]}
          aria-pressed={size === chosen}
          onClick={() => textSize.write(size)}
        >
          A
        </button>
      ))}
    </div>
  );
}
