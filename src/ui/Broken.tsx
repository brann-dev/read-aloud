import { toProblem } from "../backend/problem";
import { words } from "../words";
import { ProblemText } from "./ProblemText";

type Props = { error: unknown; onRetry: () => void };

/** The page for a fault nothing else has caught, such as a backend that does not answer. */
export function Broken({ error, onRetry }: Props) {
  // Whatever kind it claims to be, on this page only its detail is of use.
  const problem = { kind: "other", detail: toProblem(error).detail } as const;
  return (
    <main className="title-page" role="alert">
      <h1>{words.appName}</h1>
      <ProblemText problem={problem} />
      <button className="press" type="button" onClick={onRetry}>
        {words.tryAgain}
      </button>
    </main>
  );
}
