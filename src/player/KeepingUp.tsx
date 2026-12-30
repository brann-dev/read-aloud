import { useMutation, useSuspenseQuery } from "@tanstack/react-query";

import { useBackend } from "../backend/context";
import { qualityQuery } from "../backend/live";
import type { LevelId, Quality, QualityChooser } from "../backend/types";
import { useVoiceCalls } from "../desk/voiceCalls";
import { useAnnouncement } from "../ui/announcer";
import { Icon } from "../ui/Icon";
import { words } from "../words";
import styles from "./KeepingUp.module.css";

/**
 * What there is to say about the set of voices that was chosen, and what to do about it. Nothing, until one
 * of three things: this computer does not keep up with it, and the reading had to wait again and again; it
 * cannot speak at all just now, and the first set reads on; or somebody `waits` for voices that take a while
 * to begin.
 */
export function KeepingUp({ waits }: { waits: boolean }) {
  const chooser = useBackend().quality;
  const { data: quality } = useSuspenseQuery(qualityQuery(chooser));
  useAnnouncement(quality === null ? "" : (tellNow(quality, waits) ?? ""));
  if (chooser === null || quality === null) return null;
  const { standsIn, goBackTo } = quality;
  if (standsIn !== null) return <StandsIn chooser={chooser} quality={quality} standsIn={standsIn} />;
  if (goBackTo === null) return <GettingReady quality={quality} waits={waits} />;
  if (quality.next === goBackTo) {
    return (
      <div className={styles.behind}>
        <p className={styles.goingBack}>{words.quality.goingBack(goBackTo)}</p>
      </div>
    );
  }
  return <Behind chooser={chooser} using={quality.using} goBackTo={goBackTo} />;
}

/** Most of it comes while nothing is heard: the voice is being waited for. */
function tellNow({ using, standsIn, goBackTo, gettingReady }: Quality, waits: boolean): string | null {
  if (standsIn !== null) return words.quality.standsIn(standsIn.level, standsIn.problem.kind);
  if (goBackTo !== null) return words.quality.behind(using);
  if (!waits || gettingReady?.level !== using) return null;
  const { voicesGettingReady, firstTime } = words.quality;
  return gettingReady.first ? `${voicesGettingReady} ${firstTime}` : voicesGettingReady;
}

function GettingReady({ quality, waits }: { quality: Quality; waits: boolean }) {
  const says = tellNow(quality, waits);
  if (says === null) return null;
  return (
    <div className={styles.behind}>
      <p>{says}</p>
    </div>
  );
}

type StandsInProps = {
  chooser: QualityChooser;
  quality: Quality;
  standsIn: NonNullable<Quality["standsIn"]>;
};

function StandsIn({ chooser, quality, standsIn }: StandsInProps) {
  const calls = useVoiceCalls();
  const { level, problem } = standsIn;
  const tryAgain = useMutation({ mutationFn: () => chooser.choose(level) });
  const stay = useMutation({ mutationFn: () => chooser.stay(), onSuccess: () => calls.tell("focus") });
  if (quality.next === level) {
    const { gettingNameReady, firstTime } = words.quality;
    return (
      <div className={styles.behind}>
        <p className={styles.goingBack}>
          {gettingNameReady(level)}
          {quality.gettingReady?.first === true && ` ${firstTime}`}
        </p>
      </div>
    );
  }
  return (
    <div className={styles.behind}>
      <p>{words.quality.standsIn(level, problem.kind)}</p>
      {/* What was thrown away is to be fetched again, which is not done here. */}
      {problem.kind !== "damaged" && (
        <button className="button little" type="button" onClick={() => tryAgain.mutate()}>
          {words.quality.tryNameAgain(level)}
        </button>
      )}
      <button
        className={styles.stay}
        type="button"
        aria-label={words.quality.stay(quality.using)}
        onClick={() => stay.mutate()}
      >
        <Icon name="close" />
      </button>
    </div>
  );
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
