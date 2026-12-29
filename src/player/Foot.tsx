import { useEffect, useRef } from "react";
import type { Ref } from "react";

import type { Heard } from "../backend/heard";
import type { Sentence } from "../backend/types";
import { nothingHasFocus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { waitingWords } from "./control";
import type { Control } from "./control";
import styles from "./Foot.module.css";
import { MainButton } from "./MainButton";
import { Times, Track } from "./Progress";
import { TextSizeSetting } from "./TextSizeSetting";
import type { TextSize } from "./textSize";
import type { Transport } from "./useTransport";
import { VoiceSetting } from "./VoiceSetting";

type Props = {
  sentences: readonly Sentence[];
  heard: Heard;
  control: Control;
  transport: Transport;
  size: TextSize;
  onSize: (size: TextSize) => void;
  /** Offered while the page is somewhere else than the voice. */
  onGoBack: (() => void) | null;
  ref: Ref<HTMLElement>;
};

export function Foot({ sentences, heard, control, transport, size, onSize, onGoBack, ref }: Props) {
  const main = useRef<HTMLButtonElement>(null);
  const finished = heard.playback.state === "finished";
  const waiting = control.kind === "waiting";
  const voicesReady = !waiting && control.kind !== "retry-setup";

  // The play button has the focus when the page opens, when the voices are ready, and when
  // listening starts again from the end.
  useEffect(() => {
    if (nothingHasFocus()) main.current?.focus({ preventScroll: true });
  }, [finished, waiting]);

  if (finished) {
    return (
      <footer ref={ref} className={styles.foot} data-finished="true">
        <Track sentences={sentences} heard={heard} />
      </footer>
    );
  }

  function goBack(): void {
    onGoBack?.();
    // The button goes away once it has done its work, and would take the focus with it.
    main.current?.focus({ preventScroll: true });
  }

  return (
    <footer ref={ref} className={styles.foot} aria-label={words.player.controls}>
      {onGoBack !== null && (
        <button className={styles.goBack} type="button" onClick={goBack}>
          {words.player.backToReading}
        </button>
      )}
      <Track sentences={sentences} heard={heard} />
      {control.kind === "retry-setup" && (
        <div className={styles.problem}>
          <ProblemText problem={control.problem} totalBytes={control.totalBytes} />
        </div>
      )}
      {control.kind === "retry-play" && (
        <div className={styles.problem}>
          <ProblemText problem={control.problem} />
        </div>
      )}
      <div className={styles.row}>
        <div className={styles.times}>
          <Times sentences={sentences} heard={heard} />
          {control.kind === "preparing" && (
            <p className={styles.wait}>{waitingWords(control.behind)}</p>
          )}
        </div>
        <div className={styles.transport}>
          {voicesReady && <StepButton step="back" transport={transport} />}
          <MainButton ref={main} control={control} onPress={transport.press} />
          {voicesReady && <StepButton step="forward" transport={transport} />}
        </div>
        <div className={styles.settings}>
          <VoiceSetting />
          <TextSizeSetting size={size} onSize={onSize} />
        </div>
      </div>
    </footer>
  );
}

function StepButton({ step, transport }: { step: "back" | "forward"; transport: Transport }) {
  return (
    <button
      className={styles.step}
      type="button"
      aria-label={words.player[step]}
      // Not `disabled`: at the last sentence that would drop the focus out of the row.
      aria-disabled={!transport.can(step)}
      onClick={() => transport.go(step)}
    >
      <Icon name={step} />
    </button>
  );
}
