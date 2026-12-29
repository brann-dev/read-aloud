import type { Ref } from "react";

import { fetchedShare } from "../backend/fetched";
import { Icon } from "../ui/Icon";
import { words } from "../words";
import type { Control } from "./control";
import styles from "./MainButton.module.css";

type Props = { control: Control; onPress: () => void; ref: Ref<HTMLButtonElement> };

/**
 * Play, pause, try again, or how far the voices are. It is one button in all its states, so
 * that the focus stays on it when it turns from one into another.
 */
export function MainButton({ control, onPress, ref }: Props) {
  const { kind } = control;
  const label = labelOf(control);
  return (
    <button
      ref={ref}
      className={label === null ? styles.wide : styles.round}
      type="button"
      data-kind={kind}
      aria-label={label ?? undefined}
      aria-disabled={kind === "waiting"}
      onClick={onPress}
    >
      {kind === "waiting" && (
        <>
          <Ring share={fetchedShare(control)} />
          <span>{words.setup.almostReady(control.doneBytes, control.totalBytes)}</span>
        </>
      )}
      {(kind === "retry-setup" || kind === "retry-play") && words.tryAgain}
      {kind === "preparing" && <Ring share={0.28} />}
      {(kind === "preparing" || kind === "pause") && <Icon name="pause" />}
      {kind === "play" && <Icon name="play" />}
    </button>
  );
}

/** The name of a button that shows only a sign; null for one that has words on it. */
function labelOf({ kind }: Control): string | null {
  switch (kind) {
    case "play":
      return words.player.play;
    case "pause":
    case "preparing":
      return words.player.pause;
    case "waiting":
    case "retry-setup":
    case "retry-play":
      return null;
  }
}

function Ring({ share }: { share: number }) {
  return (
    <svg className={styles.ring} viewBox="0 0 56 56" aria-hidden="true">
      <circle className={styles.bed} cx="28" cy="28" r="26" />
      <circle
        className={styles.arc}
        cx="28"
        cy="28"
        r="26"
        pathLength="100"
        strokeDasharray={`${100 * share} 100`}
      />
    </svg>
  );
}
