import type { Ref } from "react";

import { fetchedShare } from "../backend/fetched";
import { Icon } from "../ui/Icon";
import { words } from "../words";
import type { Control } from "./control";
import styles from "./MainButton.module.css";

type Props = {
  control: Control;
  /** The id of the words under the button, which say what the sign on it cannot. */
  saysId: string;
  onPress: () => void;
  ref: Ref<HTMLButtonElement>;
};

/**
 * Play, pause, once more, try again. It is one button in all its states, so that the focus
 * stays on it when it turns from one into another.
 */
export function MainButton({ control, saysId, onPress, ref }: Props) {
  const { kind } = control;
  const label = labelOf(control);
  return (
    <button
      ref={ref}
      className={label === null ? "main-button" : styles.round}
      type="button"
      data-kind={kind}
      aria-label={label ?? undefined}
      aria-describedby={saysId}
      aria-disabled={kind === "waiting"}
      onClick={onPress}
    >
      {label === null && (needsTap(control) ? words.player.carryOn : words.tryAgain)}
      {kind === "waiting" && <Ring share={fetchedShare(control)} />}
      {kind === "preparing" && <Ring share={0.28} />}
      {(kind === "preparing" || kind === "pause") && <Icon name="pause" />}
      {(kind === "play" || kind === "waiting") && <Icon name="play" />}
      {kind === "again" && <Icon name="again" />}
    </button>
  );
}

/** Nothing went wrong: the phone only wants to be touched before it goes on. */
function needsTap(control: Control): boolean {
  return control.kind === "retry-play" && control.problem.kind === "needs-tap";
}

/** The name of a button that shows only a sign; null for one that has words on it. */
function labelOf({ kind }: Control): string | null {
  switch (kind) {
    case "play":
    case "waiting":
      return words.player.play;
    case "again":
      return words.text.listenAgain;
    case "pause":
    case "preparing":
      return words.player.pause;
    case "retry-setup":
    case "retry-play":
      return null;
  }
}

function Ring({ share }: { share: number }) {
  return (
    <svg className={styles.ring} viewBox="0 0 72 72" aria-hidden="true">
      <circle className={styles.bed} cx="36" cy="36" r="33.5" />
      <circle
        className={styles.arc}
        cx="36"
        cy="36"
        r="33.5"
        pathLength="100"
        strokeDasharray={`${100 * share} 100`}
      />
    </svg>
  );
}
