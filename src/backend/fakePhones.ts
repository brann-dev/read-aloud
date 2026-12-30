/** Listening on a phone, made up: a door, a picture that leads nowhere, and phones in the list. */
import { observable } from "./observable";
import type { Phone, PhoneCode, PhoneDoor, Phones } from "./types";

export type PhonesOptions = {
  /** The screens are on a phone themselves: there is no door here. */
  phone: boolean;
  /** Phones may come in already, and two have. */
  paired: boolean;
  noNetwork: boolean;
  /** It cannot be turned on. */
  phonesFail: boolean;
  /** The picture is used by an iPad as soon as it is shown. */
  used: boolean;
};

const USED_AFTER_MS = 300;
const DAY_MS = 24 * 60 * 60 * 1000;
const ADDRESS = "http://192.168.1.20:14350";
/** As the Rust side draws it, with nothing behind it. */
const CODE: PhoneCode = {
  size: 41,
  path: "M4 4h7v1h-7zM12 4h2v1h-2zM15 4h3v1h-3zM19 4h3v1h-3zM24 4h2v1h-2zM28 4h1v1h-1zM30 4h7v1h-7zM4 5h1v1h-1zM10 5h1v1h-1zM12 5h1v1h-1zM15 5h4v1h-4zM23 5h2v1h-2zM28 5h1v1h-1zM30 5h1v1h-1zM36 5h1v1h-1zM4 6h1v1h-1zM6 6h3v1h-3zM10 6h1v1h-1zM12 6h3v1h-3zM16 6h2v1h-2zM19 6h1v1h-1zM23 6h1v1h-1zM27 6h1v1h-1zM30 6h1v1h-1zM32 6h3v1h-3zM36 6h1v1h-1zM4 7h1v1h-1zM6 7h3v1h-3zM10 7h1v1h-1zM13 7h1v1h-1zM16 7h1v1h-1zM18 7h3v1h-3zM22 7h1v1h-1zM24 7h1v1h-1zM26 7h1v1h-1zM30 7h1v1h-1zM32 7h3v1h-3zM36 7h1v1h-1zM4 8h1v1h-1zM6 8h3v1h-3zM10 8h1v1h-1zM12 8h8v1h-8zM21 8h4v1h-4zM26 8h3v1h-3zM30 8h1v1h-1zM32 8h3v1h-3zM36 8h1v1h-1zM4 9h1v1h-1zM10 9h1v1h-1zM15 9h2v1h-2zM19 9h1v1h-1zM21 9h4v1h-4zM26 9h1v1h-1zM30 9h1v1h-1zM36 9h1v1h-1zM4 10h7v1h-7zM12 10h1v1h-1zM14 10h1v1h-1zM16 10h1v1h-1zM18 10h1v1h-1zM20 10h1v1h-1zM22 10h1v1h-1zM24 10h1v1h-1zM26 10h1v1h-1zM28 10h1v1h-1zM30 10h7v1h-7zM13 11h1v1h-1zM16 11h3v1h-3zM22 11h3v1h-3zM4 12h1v1h-1zM7 12h7v1h-7zM15 12h4v1h-4zM21 12h2v1h-2zM26 12h2v1h-2zM29 12h1v1h-1zM32 12h1v1h-1zM34 12h3v1h-3zM4 13h1v1h-1zM7 13h1v1h-1zM9 13h1v1h-1zM12 13h4v1h-4zM17 13h1v1h-1zM23 13h2v1h-2zM26 13h4v1h-4zM32 13h3v1h-3zM36 13h1v1h-1zM5 14h1v1h-1zM7 14h2v1h-2zM10 14h1v1h-1zM13 14h2v1h-2zM17 14h1v1h-1zM21 14h2v1h-2zM24 14h4v1h-4zM32 14h5v1h-5zM4 15h1v1h-1zM6 15h1v1h-1zM9 15h1v1h-1zM12 15h2v1h-2zM15 15h3v1h-3zM20 15h1v1h-1zM23 15h1v1h-1zM25 15h1v1h-1zM27 15h2v1h-2zM30 15h2v1h-2zM34 15h3v1h-3zM4 16h1v1h-1zM6 16h1v1h-1zM10 16h8v1h-8zM21 16h2v1h-2zM24 16h5v1h-5zM30 16h1v1h-1zM32 16h1v1h-1zM5 17h1v1h-1zM7 17h2v1h-2zM11 17h3v1h-3zM17 17h2v1h-2zM20 17h1v1h-1zM24 17h3v1h-3zM28 17h1v1h-1zM30 17h1v1h-1zM32 17h3v1h-3zM4 18h1v1h-1zM6 18h1v1h-1zM9 18h3v1h-3zM13 18h1v1h-1zM15 18h2v1h-2zM19 18h1v1h-1zM22 18h1v1h-1zM24 18h1v1h-1zM27 18h1v1h-1zM29 18h1v1h-1zM31 18h1v1h-1zM34 18h1v1h-1zM4 19h4v1h-4zM9 19h1v1h-1zM13 19h1v1h-1zM15 19h1v1h-1zM20 19h1v1h-1zM24 19h1v1h-1zM26 19h1v1h-1zM28 19h3v1h-3zM34 19h1v1h-1zM36 19h1v1h-1zM6 20h1v1h-1zM9 20h3v1h-3zM14 20h1v1h-1zM21 20h3v1h-3zM30 20h5v1h-5zM5 21h3v1h-3zM11 21h2v1h-2zM16 21h1v1h-1zM18 21h1v1h-1zM20 21h1v1h-1zM23 21h1v1h-1zM25 21h1v1h-1zM28 21h3v1h-3zM32 21h1v1h-1zM34 21h1v1h-1zM4 22h3v1h-3zM10 22h3v1h-3zM14 22h1v1h-1zM16 22h2v1h-2zM21 22h10v1h-10zM33 22h3v1h-3zM4 23h1v1h-1zM6 23h1v1h-1zM8 23h2v1h-2zM14 23h1v1h-1zM16 23h2v1h-2zM22 23h3v1h-3zM27 23h1v1h-1zM29 23h8v1h-8zM4 24h1v1h-1zM10 24h4v1h-4zM15 24h1v1h-1zM17 24h3v1h-3zM23 24h3v1h-3zM27 24h3v1h-3zM32 24h2v1h-2zM36 24h1v1h-1zM4 25h4v1h-4zM12 25h3v1h-3zM16 25h2v1h-2zM20 25h1v1h-1zM26 25h1v1h-1zM28 25h3v1h-3zM4 26h1v1h-1zM6 26h1v1h-1zM8 26h1v1h-1zM10 26h7v1h-7zM18 26h5v1h-5zM25 26h1v1h-1zM33 26h1v1h-1zM35 26h2v1h-2zM4 27h1v1h-1zM7 27h1v1h-1zM12 27h3v1h-3zM18 27h1v1h-1zM20 27h1v1h-1zM27 27h1v1h-1zM29 27h1v1h-1zM31 27h4v1h-4zM4 28h2v1h-2zM7 28h1v1h-1zM9 28h2v1h-2zM14 28h1v1h-1zM16 28h1v1h-1zM20 28h4v1h-4zM26 28h9v1h-9zM36 28h1v1h-1zM12 29h3v1h-3zM17 29h2v1h-2zM21 29h2v1h-2zM24 29h1v1h-1zM28 29h1v1h-1zM32 29h1v1h-1zM34 29h1v1h-1zM36 29h1v1h-1zM4 30h7v1h-7zM12 30h2v1h-2zM17 30h3v1h-3zM22 30h2v1h-2zM25 30h4v1h-4zM30 30h1v1h-1zM32 30h1v1h-1zM34 30h1v1h-1zM4 31h1v1h-1zM10 31h1v1h-1zM12 31h1v1h-1zM15 31h2v1h-2zM21 31h6v1h-6zM28 31h1v1h-1zM32 31h1v1h-1zM34 31h1v1h-1zM4 32h1v1h-1zM6 32h3v1h-3zM10 32h1v1h-1zM12 32h3v1h-3zM16 32h2v1h-2zM20 32h3v1h-3zM27 32h6v1h-6zM4 33h1v1h-1zM6 33h3v1h-3zM10 33h1v1h-1zM12 33h1v1h-1zM16 33h1v1h-1zM18 33h1v1h-1zM21 33h1v1h-1zM23 33h1v1h-1zM25 33h3v1h-3zM33 33h3v1h-3zM4 34h1v1h-1zM6 34h3v1h-3zM10 34h1v1h-1zM14 34h1v1h-1zM16 34h1v1h-1zM18 34h1v1h-1zM20 34h5v1h-5zM27 34h2v1h-2zM31 34h2v1h-2zM35 34h2v1h-2zM4 35h1v1h-1zM10 35h1v1h-1zM13 35h5v1h-5zM21 35h4v1h-4zM28 35h2v1h-2zM32 35h1v1h-1zM34 35h3v1h-3zM4 36h7v1h-7zM12 36h2v1h-2zM16 36h2v1h-2zM20 36h5v1h-5zM26 36h1v1h-1zM31 36h1v1h-1zM33 36h2v1h-2z",
};

export function createPhoneDoor({ paired, noNetwork, phonesFail, used }: PhonesOptions): PhoneDoor {
  const known: Phone[] = [
    { id: 2, kind: "iphone", pairedAt: Date.now() - DAY_MS },
    { id: 1, kind: "android", pairedAt: Date.now() - 40 * DAY_MS },
  ];
  const phones = observable<Phones>({
    listening: paired ? { state: "on", address: ADDRESS, code: null } : { state: "off" },
    paired: paired ? known : [],
  });

  let coming: ReturnType<typeof setTimeout> | undefined;

  function show(on: boolean): void {
    const { paired: list } = phones.get();
    if (!on) return phones.set({ listening: { state: "off" }, paired: list });
    if (phonesFail) {
      const problem = { kind: "other", detail: "made up: nothing can listen here" } as const;
      return phones.set({ listening: { state: "failed", problem }, paired: list });
    }
    const listening = noNetwork
      ? ({ state: "on", address: null, code: null } as const)
      : ({ state: "on", address: ADDRESS, code: CODE } as const);
    phones.set({ listening, paired: list });
    clearTimeout(coming);
    if (used && list.every(({ kind }) => kind !== "ipad")) coming = setTimeout(comeIn, USED_AFTER_MS);
  }

  function comeIn(): void {
    const ipad: Phone = { id: 3, kind: "ipad", pairedAt: Date.now() };
    phones.set({
      listening: { state: "on", address: ADDRESS, code: null },
      paired: [ipad, ...phones.get().paired],
    });
  }

  return {
    state: async () => phones.get(),
    onChange: phones.onChange,
    turn: async (on) => show(on),
    newCode: async () => show(true),
    forget: async (id) => {
      const { listening, paired: list } = phones.get();
      phones.set({ listening, paired: list.filter((phone) => phone.id !== id) });
    },
  };
}
