import { Link } from "@tanstack/react-router";

import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import { AddProblem } from "./AddProblem";
import { useAddSheet } from "./AddProvider";
import styles from "./Ask.module.css";
import { ChooseFile } from "./ChooseFile";

/** The page while there is nothing to show yet: every way to add the first thing. */
export function Ask() {
  const sheet = useAddSheet();
  useWindowTitle(words.appName);
  return (
    <main className={styles.page}>
      <div className={styles.inner}>
        <h1>{words.add.question}</h1>
        <div className={styles.file}>
          <ChooseFile />
        </div>
        <ul className={styles.ways} role="list">
          <WayIn
            name={words.add.text}
            about={words.add.about.text}
            onPress={() => sheet.open({ way: "text" })}
          />
          <WayIn
            name={words.add.link}
            about={words.add.about.link}
            onPress={() => sheet.open({ way: "link" })}
          />
          <WayIn
            name={words.add.story}
            about={words.add.about.story}
            onPress={() => sheet.add({ way: "story" })}
          />
        </ul>
        {sheet.way === null && <AddProblem />}
        <Link className={styles.settings} to="/settings">
          {words.settings.title}
        </Link>
      </div>
    </main>
  );
}

function WayIn({ name, about, onPress }: { name: string; about: string; onPress: () => void }) {
  return (
    <li>
      <button type="button" onClick={onPress}>
        <b>{name}</b> <span>{about}</span>
      </button>
    </li>
  );
}
