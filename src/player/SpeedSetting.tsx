import { toProblem } from "../backend/problem";
import { useSetSpeed, useSpeed } from "../backend/speed";
import { SPEEDS } from "../backend/types";
import { Choices } from "../ui/Choices";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { BarSetting } from "./BarSetting";
import styles from "./VoiceList.module.css";

const CHOICES = SPEEDS.map((speed) => ({
  id: String(speed),
  name: words.player.times(speed),
  note: speed === 1 ? words.player.normalSpeed : null,
}));

export function SpeedSetting() {
  const speed = useSpeed();
  const setSpeed = useSetSpeed();

  function choose(id: string): void {
    const chosen = SPEEDS.find((one) => String(one) === id);
    if (chosen !== undefined) setSpeed.mutate(chosen);
  }

  return (
    <BarSetting name={words.player.speed} value={words.player.times(speed)} small>
      {setSpeed.error !== null && (
        <div className={styles.note}>
          <ProblemText problem={toProblem(setSpeed.error)} />
        </div>
      )}
      <Choices
        label={words.player.speed}
        choices={CHOICES}
        chosen={String(speed)}
        onChoose={choose}
      />
    </BarSetting>
  );
}
