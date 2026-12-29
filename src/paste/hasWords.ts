/** Whether there is anything in a text to say: a letter or a digit, of any alphabet. */
export function hasWords(text: string): boolean {
  return /[\p{L}\p{N}]/u.test(text);
}
