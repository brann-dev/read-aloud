import { useMutation, useSuspenseQuery } from "@tanstack/react-query";

import { useBackend } from "../backend/context";
import { sleepTimerQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { SLEEP_CHOICES } from "../backend/types";
import type { SleepChoice, SleepTimer } from "../backend/types";
import { Choices } from "../ui/Choices";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { BarSetting } from "./BarSetting";
import styles from "./VoiceList.module.css";

type Props = {
  /** How many chapters there are in what is being read, or null while that is not known. */
  chapters: number | null;
};

/** After how much listening the reading pauses by itself. The button says what is left. */
export function SleepSetting({ chapters }: Props) {
  const backend = useBackend();
  const { data: timer } = useSuspenseQuery(sleepTimerQuery(backend));
  // What it was set to comes back as a message, with the minutes.
  const set = useMutation({ mutationFn: (choice: SleepChoice) => backend.setSleepTimer(choice) });

  function choose(id: string): void {
    const chosen = SLEEP_CHOICES.find((one) => String(one) === id);
    if (chosen !== undefined) set.mutate(chosen);
  }

  return (
    <BarSetting name={words.player.sleepTimer} value={leftOf(timer)} small>
      {set.error !== null && (
        <div className={styles.note}>
          <ProblemText problem={toProblem(set.error)} />
        </div>
      )}
      <Choices
        label={words.player.sleepTimer}
        choices={SLEEP_CHOICES.map((choice) => {
          const none = choice === "end-of-chapter" && chapters === 1;
          const more = none ? { about: words.player.noChapters, disabled: true } : {};
          return { id: String(choice), name: nameOf(choice), ...more };
        })}
        chosen={String(timer.choice)}
        onChoose={choose}
        // The same minutes once more: they begin anew.
        onChooseAgain={choose}
      />
      <p className={styles.after}>{words.player.sleepNote}</p>
    </BarSetting>
  );
}

function nameOf(choice: SleepChoice): string {
  if (choice === "off") return words.player.sleepOff;
  return choice === "end-of-chapter"
    ? words.player.sleepAtChapterEnd
    : words.player.sleepMinutes(choice);
}

function leftOf({ choice, minutesLeft }: SleepTimer): string {
  return minutesLeft === null ? nameOf(choice) : words.player.sleepLeft(minutesLeft);
}
