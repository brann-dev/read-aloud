import { useMutation, useSuspenseQuery } from "@tanstack/react-query";

import { useBackend } from "../backend/context";
import { qualityQuery } from "../backend/live";
import type { LevelId, QualityChooser } from "../backend/types";
import { useVoiceCalls } from "../desk/voiceCalls";
import { useAnnouncement } from "../ui/announcer";
import { Icon } from "../ui/Icon";
import { words } from "../words";
import styles from "./KeepingUp.module.css";

/**
 * That this computer does not keep up with the voice quality that was chosen, and the way back to one
 * that it does keep up with. There is nothing to see until the reading had to wait again and again.
 */
export function KeepingUp() {
  const chooser = useBackend().quality;
  const { data: quality } = useSuspenseQuery(qualityQuery(chooser));
  const goBackTo = quality?.goBackTo ?? null;
  // It comes while nothing is heard: the voice is being waited for.
  useAnnouncement(quality === null || goBackTo === null ? "" : words.quality.behind(quality.using));
  if (chooser === null || quality === null || goBackTo === null) return null;
  if (quality.next === goBackTo) {
    return (
      <div className={styles.behind}>
        <p className={styles.goingBack}>{words.quality.goingBack(goBackTo)}</p>
      </div>
    );
  }
  return <Behind chooser={chooser} using={quality.using} goBackTo={goBackTo} />;
}

type Props = { chooser: QualityChooser; using: LevelId; goBackTo: LevelId };

function Behind({ chooser, using, goBackTo }: Props) {
  const calls = useVoiceCalls();
  // What was pressed goes away with this line.
  const done = (): void => calls.tell("focus");
  const goBack = useMutation({ mutationFn: () => chooser.choose(goBackTo), onSuccess: done });
  const stay = useMutation({ mutationFn: () => chooser.stay(), onSuccess: done });
  return (
    <div className={styles.behind}>
      <p>{words.quality.behind(using)}</p>
      <button className="button little" type="button" onClick={() => goBack.mutate()}>
        {words.quality.goBack(goBackTo)}
      </button>
      <button
        className={styles.stay}
        type="button"
        aria-label={words.quality.stay(using)}
        onClick={() => stay.mutate()}
      >
        <Icon name="close" />
      </button>
    </div>
  );
}
