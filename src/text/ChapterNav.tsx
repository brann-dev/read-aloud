import { useSpeed } from "../backend/speed";
import type { Chapter } from "../backend/types";
import { Icon } from "../ui/Icon";
import { PlayingMark } from "../ui/PlayingMark";
import { Pop } from "../ui/Pop";
import { Scroller } from "../ui/Scroller";
import { words } from "../words";
import styles from "./ChapterNav.module.css";

type Props = {
  chapters: readonly Chapter[];
  /** The one on the page. */
  shown: number;
  /** The one the voice is speaking in, if it speaks and reads this document. */
  sounding: number | null;
  /** Turning to a chapter only shows it. The voice stays where it is. */
  onShow: (chapter: number) => void;
};

/** Which chapter this is, on a button that opens the list; the one before, and the next. */
export function ChapterNav({ chapters, shown, sounding, onShow }: Props) {
  const speed = useSpeed();
  return (
    <nav className={styles.nav} aria-label={words.chapters.all}>
      <Turn
        name={words.chapters.previous}
        icon="left"
        onTurn={shown > 0 ? () => onShow(shown - 1) : null}
      />
      <Pop
        title={words.chapters.all}
        opens="below"
        buttonClass={`bare-button ${styles.current}`}
        button={
          <>
            {words.chapters.of(shown, chapters.length)}
            <Icon name="down" />
          </>
        }
      >
        {(close) => (
          <Scroller className={styles.list}>
            <ol>
              {chapters.map(({ title, estimatedMs }, chapter) => (
                <li key={chapter}>
                  <button
                    type="button"
                    aria-current={chapter === shown ? "true" : undefined}
                    onClick={() => {
                      onShow(chapter);
                      close();
                    }}
                  >
                    <span className={styles.number}>
                      {chapter === sounding ? (
                        <span className={styles.sounding}>
                          <PlayingMark />
                          <span className="for-screen-readers">{words.player.voiceNow}</span>
                        </span>
                      ) : (
                        // Without a name of its own a chapter is called by its number already.
                        title !== null && chapter + 1
                      )}
                    </span>
                    <span className={styles.title}>{title ?? words.chapters.unnamed(chapter)}</span>
                    <span className={styles.length}>{words.player.length(estimatedMs / speed)}</span>
                  </button>
                </li>
              ))}
            </ol>
          </Scroller>
        )}
      </Pop>
      <Turn
        name={words.chapters.next}
        icon="right"
        onTurn={shown + 1 < chapters.length ? () => onShow(shown + 1) : null}
      />
    </nav>
  );
}

type TurnProps = { name: string; icon: "left" | "right"; onTurn: (() => void) | null };

function Turn({ name, icon, onTurn }: TurnProps) {
  return (
    <button
      className={styles.turn}
      type="button"
      aria-label={name}
      title={name}
      // Not `disabled`: that would drop the focus at the first chapter and at the last.
      aria-disabled={onTurn === null}
      onClick={() => onTurn?.()}
    >
      <Icon name={icon} />
    </button>
  );
}
