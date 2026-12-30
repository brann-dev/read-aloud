import { useMutation, useSuspenseQuery } from "@tanstack/react-query";
import { useEffect, useId, useState } from "react";
import type { CSSProperties, ReactNode } from "react";

import { useBackend } from "../backend/context";
import { qualityQuery, setupQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { useSamples } from "../backend/samples";
import type { Samples } from "../backend/samples";
import { LEVELS } from "../backend/types";
import type { Level, LevelId, Quality, QualityChooser } from "../backend/types";
import { useAnnounce, useAnnouncement } from "../ui/announcer";
import { Icon } from "../ui/Icon";
import { PlayingMark } from "../ui/PlayingMark";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { RemoveQuality } from "./RemoveQuality";
import styles from "./VoiceQuality.module.css";

/** The sets of voices: what there is, what suits this computer, and getting and removing it. */
export function VoiceQuality({ chooser }: { chooser: QualityChooser }) {
  const { data: quality } = useSuspenseQuery(qualityQuery(chooser));
  const { data: setup } = useSuspenseQuery(setupQuery(useBackend()));
  const isReady = setup.state === "ready";
  const using = quality?.using;
  useEffect(() => {
    // And once more with another one: what was an estimate of it can be measured now. Nothing is
    // lost if it cannot be found out.
    if (isReady) chooser.find().catch(() => undefined);
  }, [chooser, isReady, using]);

  if (quality === null) return null;
  if (!isReady) return <p className={styles.later}>{words.quality.later}</p>;
  return <Choice chooser={chooser} quality={quality} />;
}

function Choice({ chooser, quality }: { chooser: QualityChooser; quality: Quality }) {
  const { levels, using, next, gettingReady } = quality;
  const group = useId();
  const announce = useAnnounce();
  // The name of a voice's sample is that of its set and its own.
  const samples = useSamples((name) => {
    const [level, voice] = name.split("/");
    return chooser.sample(level as LevelId, voice);
  });
  const [removing, setRemoving] = useState<Level | null>(null);
  const choose = useMutation({ mutationFn: (id: LevelId) => chooser.choose(id) });
  const stop = useMutation({ mutationFn: (id: LevelId) => chooser.stop(id) });
  useNews(quality, !choose.isIdle);

  // The check mark moves at once to one that only has to get ready.
  const isNextHere = levels.some(({ id, state }) => id === next && state === "here");
  const chosen = isNextHere ? next : using;
  const refused = choose.error ?? stop.error ?? samples.error;
  return (
    <>
      <p className={styles.later}>{words.quality.lede}</p>
      <div className={styles.levels} role="radiogroup" aria-label={words.quality.title}>
        {levels.map((level) => {
          const { id } = level;
          return (
            <Row
              key={id}
              level={level}
              group={group}
              isChosen={id === chosen}
              isNext={id === next}
              isUsed={id === using}
              isFirstTime={gettingReady?.level === id && gettingReady.first}
              samples={samples}
              onChoose={() => choose.mutate(id)}
              onStop={() => stop.mutate(id)}
              onRemove={() => setRemoving(level)}
            />
          );
        })}
      </div>
      {refused !== null && (
        <div role="alert">
          <ProblemText problem={toProblem(refused)} />
        </div>
      )}
      {levels.some(({ keepsUp }) => keepsUp?.measured === false) && (
        <p className={styles.later}>{words.quality.estimate}</p>
      )}
      {removing !== null && (
        <RemoveQuality
          chooser={chooser}
          level={removing}
          readsOnIn={removing.id === using ? LEVELS[0] : null}
          onRemoved={() => announce(words.quality.announce.removed(removing.id))}
          onDone={() => setRemoving(null)}
        />
      )}
    </>
  );
}

/**
 * Tells a screen reader that another one is in use, and to somebody who has `asked` for one why it
 * could not be had.
 */
function useNews({ levels, using }: Quality, asked: boolean): void {
  const [atFirst] = useState(using);
  const [changed, setChanged] = useState(false);
  if (!changed && using !== atFirst) setChanged(true);
  useAnnouncement(changed ? words.quality.announce.inUse(using) : "");
  const troubles = levels.flatMap((level) =>
    level.state === "stopped" && level.problem !== null
      ? [words.quality.problem(level.problem.kind, level.bytes)]
      : [],
  );
  useAnnouncement(asked ? troubles.join(" ") : "");
}

type RowProps = {
  level: Level;
  /** What ties the choices together. */
  group: string;
  isChosen: boolean;
  isNext: boolean;
  /** It speaks now. */
  isUsed: boolean;
  /** It is being got ready as it never was on this computer. */
  isFirstTime: boolean;
  samples: Samples;
  onChoose: () => void;
  onStop: () => void;
  onRemove: () => void;
};

function Row(props: RowProps) {
  const { level, group, isChosen, isNext, isUsed, isFirstTime, samples } = props;
  const { onChoose, onStop, onRemove } = props;
  const { id, bytes, voices, marksWords } = level;
  const reader = voices.find(({ id }) => id === level.voice)?.name;
  const aboutId = useId();
  const { name, about } = words.quality.levels[id];
  const isPartlyHere = level.state === "stopped" && level.doneBytes > 0;
  // One that is here is tried all the same: the card may have come back.
  const canBeHad = level.state === "here" || level.state === "fetching" || mayFetch(level);
  return (
    <div className={styles.row}>
      <Sample
        className={styles.sample}
        samples={samples}
        name={id}
        play={words.quality.sample(id)}
        stop={words.quality.stopSample(id)}
      />
      <div className={styles.what}>
        <label>
          <input
            type="radio"
            name={group}
            value={id}
            checked={isChosen}
            // The arrow keys choose what they come to, and must not begin to download it.
            disabled={level.state !== "here"}
            aria-describedby={aboutId}
            onChange={onChoose}
          />
          <span className={styles.name}>{name}</span>
          <span className={styles.check}>
            <Icon name="check" />
          </span>
        </label>
        <div id={aboutId}>
          <p>{about}</p>
          <p className={styles.fit}>
            {whatToExpect(level)}
            {!marksWords && ` ${words.quality.noMarks}`}
          </p>
          {isUsed && reader !== undefined && (
            <p className={styles.fit}>{words.quality.reads(reader)}</p>
          )}
        </div>
        {/* Those of the set in use are in the list above. */}
        {!isUsed && <ItsVoices level={level} samples={samples} />}
        <Progress level={level} isNext={isNext} isFirstTime={isFirstTime} />
        {id !== LEVELS[0] && (canBeHad || isPartlyHere) && (
          <div className={styles.actions}>
            {/* The same button whatever it does, so that the keyboard does not lose it. */}
            {canBeHad && (
              <MainAction level={level} onChoose={onChoose} onStop={onStop} onRemove={onRemove} />
            )}
            {isPartlyHere && (
              <button
                className="button little"
                type="button"
                aria-label={words.quality.removeIt(id)}
                onClick={onRemove}
              >
                {words.quality.remove}
              </button>
            )}
          </div>
        )}
        {level.state === "fetching" && <Rule id={id} share={level.doneBytes / bytes} />}
      </div>
    </div>
  );
}

/** Not before it is known whether this computer has the graphics card that it needs, and not without. */
function mayFetch({ card }: Level): boolean {
  return card === null || card.fit === "well" || card.fit === "perhaps";
}

/** Whether this computer keeps up. What was heard of it counts more than what its graphics card promises. */
function whatToExpect({ card, keepsUp }: Level): string {
  if (card !== null && keepsUp === null) return words.quality.card(card);
  return keepsUp === null ? words.quality.finding : words.quality.keepsUp(keepsUp);
}

/** Every voice of a set that is not in use, to be heard: also before it is here. */
function ItsVoices({ level: { id, voices }, samples }: { level: Level; samples: Samples }) {
  return (
    <details className={styles.its}>
      <summary>{words.quality.hearIts(voices.length)}</summary>
      <ul>
        {voices.map((voice) => (
          <li key={voice.id}>
            <Sample
              className={styles.voice}
              samples={samples}
              name={`${id}/${voice.id}`}
              play={words.quality.sampleOf(voice.name, id)}
              stop={words.quality.stopSampleOf(voice.name, id)}
            >
              <span>{voice.name}</span>
            </Sample>
          </li>
        ))}
      </ul>
    </details>
  );
}

type SampleProps = {
  className: string | undefined;
  samples: Samples;
  /** What its recording is known by. */
  name: string;
  /** What pressing it does, while the recording is not heard and while it is. */
  play: string;
  stop: string;
  children?: ReactNode;
};

function Sample({ className, samples, name, play, stop, children }: SampleProps) {
  const sounds = samples.sounding === name;
  return (
    <button
      className={className}
      type="button"
      data-sounds={sounds}
      aria-label={sounds ? stop : play}
      onClick={() => (sounds ? samples.stop() : samples.play(name))}
    >
      {sounds ? <PlayingMark /> : <Icon name="play" />}
      {children}
    </button>
  );
}

/** How far it is on its way, or what became of that. */
function Progress({ level, isNext, isFirstTime }: Pick<RowProps, "level" | "isNext" | "isFirstTime">) {
  const { bytes } = level;
  switch (level.state) {
    case "absent":
      return null;
    case "fetching":
      return <p className={styles.progress}>{words.quality.coming(level.doneBytes, bytes, isNext)}</p>;
    case "stopped":
      return level.problem === null ? (
        <p className={styles.progress}>{words.quality.partly(level.doneBytes, bytes)}</p>
      ) : (
        <ProblemText
          problem={level.problem}
          says={words.quality.problem(level.problem.kind, bytes)}
        />
      );
    case "here":
      return isNext ? (
        <p className={styles.progress}>
          {words.quality.gettingReady}
          {isFirstTime && ` ${words.quality.firstTime}`}
        </p>
      ) : null;
  }
}

type ActionProps = Pick<RowProps, "level" | "onChoose" | "onStop" | "onRemove">;

function MainAction({ level, onChoose, onStop, onRemove }: ActionProps) {
  const { label, name, act } = mainAction({ level, onChoose, onStop, onRemove });
  return (
    <button className="button little" type="button" aria-label={name} onClick={act}>
      {label}
    </button>
  );
}

function mainAction({ level, onChoose, onStop, onRemove }: ActionProps) {
  const { id, bytes } = level;
  const say = words.quality;
  switch (level.state) {
    case "absent":
      return { label: say.get(bytes), name: say.getIt(id), act: onChoose };
    case "fetching":
      return { label: say.stop, name: say.stopIt(id), act: onStop };
    case "stopped":
      return level.problem === null
        ? { label: say.carryOn, name: say.carryOnWith(id), act: onChoose }
        : { label: words.tryAgain, name: say.tryAgainWith(id), act: onChoose };
    case "here":
      return { label: say.remove, name: say.removeIt(id), act: onRemove };
  }
}

/** Filled as far as it is here. */
function Rule({ id, share }: { id: LevelId; share: number }) {
  const at: CSSProperties & { "--done": number } = { "--done": Math.min(1, share) };
  return (
    <span
      className={styles.rule}
      style={at}
      role="progressbar"
      aria-label={words.quality.comingName(id)}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(share * 100)}
    />
  );
}
