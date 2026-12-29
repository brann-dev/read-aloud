import { words } from "../words";
import { Choices } from "./Choices";
import { Setting } from "./Setting";
import { TEXT_SIZES } from "./textSize";
import type { TextSize } from "./textSize";

type Props = { size: TextSize; onSize: (size: TextSize) => void };

const CHOICES = TEXT_SIZES.map((id) => ({ id, name: words.player.textSizes[id] }));

export function TextSizeSetting({ size, onSize }: Props) {
  return (
    <Setting label={words.player.textSize} value={words.player.textSizes[size]}>
      <Choices
        label={words.player.textSize}
        choices={CHOICES}
        chosen={size}
        onChoose={onSize}
      />
    </Setting>
  );
}
