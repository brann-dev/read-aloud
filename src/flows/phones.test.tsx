// @vitest-environment happy-dom
import { screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { createFakeBackend, fakeOptions } from "../backend/fake";
import type { PhoneDoor, Phones } from "../backend/types";
import { speakOn } from "../words";
import { place, press, pressKey, said, settled, setUpWindow, spoken, startApp } from "./startApp";

setUpWindow();
afterEach(() => speakOn("computer"));

/** The made-up door, which notes what is asked of it and can be told what to say. */
function door(fake = "desk") {
  const { phones } = createFakeBackend(fakeOptions(`?fake=${fake}`));
  if (phones === null) throw new Error("there is a door at a computer");
  let tell: (phones: Phones) => void = () => undefined;
  const watched = {
    ...phones,
    turn: vi.fn(phones.turn),
    newCode: vi.fn(phones.newCode),
    forget: vi.fn(phones.forget),
    onChange: (listener: (phones: Phones) => void) => {
      tell = listener;
      return phones.onChange(listener);
    },
  } satisfies PhoneDoor;
  return { ...watched, tell: (now: Phones) => settled(() => tell(now)) };
}

const picture = (): HTMLElement | null => screen.queryByRole("img", { name: "The picture to point a phone at" });
const address = "http://192.168.1.20:14350";

test("is off, and turned on shows the picture and the address", async () => {
  const phones = door();
  startApp({ fake: "desk", phones });
  await press("Listen on my phone", "link");
  const turn = screen.getByRole<HTMLInputElement>("switch", { name: "Let phones listen" });
  expect(turn.checked).toBe(false);
  expect(picture()).toBeNull();
  expect(phones.newCode).not.toHaveBeenCalled();
  await press("Let phones listen", "switch");
  expect(phones.turn).toHaveBeenCalledExactlyOnceWith(true);
  expect(picture()).not.toBeNull();
  expect(screen.getByText(address)).toBeTruthy();
  await press("Let phones listen", "switch");
  expect(phones.turn).toHaveBeenLastCalledWith(false);
  expect(picture()).toBeNull();
});

test("asks for a picture when it is opened, and not again by itself when that is used", async () => {
  const phones = door("desk,phones");
  startApp({ fake: "desk", at: "/phones", phones });
  await screen.findByRole("heading", { name: "Let a phone in" });
  await settled(() => undefined);
  expect(phones.newCode).toHaveBeenCalledOnce();
  expect(picture()).not.toBeNull();

  const { paired } = await phones.state();
  const ipad = { id: 3, kind: "ipad", pairedAt: Date.UTC(2026, 11, 29, 12) } as const;
  await phones.tell({ listening: { state: "on", address, code: null }, paired: [ipad, ...paired] });
  expect(within(screen.getByRole("main")).getByText("iPad was let in.")).toBeTruthy();
  expect(said()).toContain("iPad was let in.");
  expect(phones.newCode).toHaveBeenCalledOnce();
  await press("Let another phone in");
  expect(phones.newCode).toHaveBeenCalledTimes(2);
  expect(picture()).not.toBeNull();
});

test("a picture that is too old is followed by another when it is asked for", async () => {
  const phones = door();
  startApp({ fake: "desk", at: "/phones", phones });
  await press("Let phones listen", "switch");
  await phones.tell({ listening: { state: "on", address, code: null }, paired: [] });
  expect(screen.queryByText(/was let in/)).toBeNull();
  await press("Show the picture");
  expect(phones.newCode).toHaveBeenCalledOnce();
});

test("lists the phones, and forgets one", async () => {
  const phones = door("desk,phones");
  startApp({ fake: "desk", at: "/phones", phones });
  const list = within(await screen.findByRole("region", { name: "Phones that can listen" }));
  expect(list.getAllByRole("listitem").map(({ textContent }) => textContent)).toEqual([
    expect.stringMatching(/^iPhoneLet in on \d+ \w+ \d{4}Forget$/),
    expect.stringMatching(/^Android phoneLet in on /),
  ]);
  await press(/^Forget iPhone/);
  expect(phones.forget).toHaveBeenCalledExactlyOnceWith(2);
  expect(list.getAllByRole("listitem").length).toBe(1);
  expect(said()).toContain("Forgotten: iPhone");
});

test("says what is in the way", async () => {
  startApp({ fake: "desk", at: "/phones", phones: door("desk,no-network") });
  await press("Let phones listen", "switch");
  expect(screen.getByText(/on no Wi-Fi or home network/)).toBeTruthy();
});

test("offers another try when it cannot be turned on", async () => {
  const phones = door("desk,phones-fail");
  startApp({ fake: "desk", at: "/phones", phones });
  await press("Let phones listen", "switch");
  expect(screen.getByRole("alert").textContent).toContain("Phones can’t be let in just now.");
  await press("Try again");
  expect(phones.turn).toHaveBeenCalledTimes(2);
});

test("Escape and Close lead back", async () => {
  const app = startApp({ fake: "desk", at: "/phones" });
  await press("Close", "link");
  expect(app.path()).toBe("/read/5");
  await press("Listen on my phone", "link");
  await pressKey("Escape");
  expect(app.path()).toBe("/read/5");
});

test("a phone is not asked to let phones in, nor to drop files", async () => {
  speakOn("phone");
  const app = startApp({ fake: "desk", at: "/phones", phones: null, quality: null });
  await screen.findByRole("button", { name: "Play" });
  expect(app.path()).toBe("/read/5");
  expect(screen.queryByRole("link", { name: "Listen on my phone" })).toBeNull();
  await press("Add");
  expect(document.body.textContent).not.toMatch(/drop/i);
  await press("Settings", "link");
  expect(screen.getByRole("radio", { name: "The same as this phone" })).toBeTruthy();
  expect(document.body.textContent).not.toContain("this computer");
});

test("a phone that wants a tap is given a button that says so", async () => {
  const app = startApp({ fake: "desk", phones: null });
  await screen.findByRole("button", { name: "Play" });
  await app.playback({ state: "playing", ...spoken(5) });
  const problem = { kind: "needs-tap", detail: "NotAllowedError" } as const;
  await app.playback({ state: "failed", ...place(6), problem });
  await press("Tap to carry on");
  expect(app.backend.play).toHaveBeenCalledExactlyOnceWith(place(6));
});
