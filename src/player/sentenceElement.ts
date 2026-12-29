/** The element of a sentence, by its index. */
export function sentenceElement(text: HTMLElement | null, index: number): HTMLElement | null {
  return text?.querySelector<HTMLElement>(`[data-sentence="${index}"]`) ?? null;
}

/** The index of the sentence that `target` is in, or null when it is in none. */
export function sentenceIndexOf(target: EventTarget): number | null {
  if (!(target instanceof Element)) return null;
  const index = target.closest<HTMLElement>("[data-sentence]")?.dataset["sentence"];
  return index === undefined ? null : Number(index);
}
