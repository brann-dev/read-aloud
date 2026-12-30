// @vitest-environment happy-dom
import { act, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import type { Level, Quality, QualityChooser, Voice } from "../backend/types";
import { place, press, said, setUpWindow, spoken, startApp, status } from "./startApp";

setUpWindow();

const heart: Voice = { id: "af_heart", name: "Heart", accent: "american", speaker: "woman" };
const lewis: Voice = { id: "bm_lewis", name: "Lewis", accent: "british", speaker: "man" };
const edwin: Voice = { id: "ph_edwin", name: "Edwin", accent: "british", speaker: "man" };
const hadley: Voice = { id: "ph_hadley", name: "Hadley", accent: "american", speaker: "woman" };

const standard: Level = {
  id: "standard",
  bytes: 99_000_000,
  voices: [heart, lewis],
  voice: "af_heart",
  marksWords: true,
  keepsUp: { normal: "well", double: "well", measured: true },
  card: null,
  state: "here",
};
const absent: Level = {
  id: "storyteller",
  bytes: 67_868_585,
  voices: [edwin, hadley],
  voice: "ph_hadley",
  marksWords: true,
  keepsUp: { normal: "well", double: "well", measured: false },
  card: null,
  state: "absent",
};
const { state: _, ...teller } = absent;
const here: Level = { ...teller, state: "here" };
const detail: Level = { ...standard, id: "better", bytes: 325_532_171, state: "absent" };

const characters: Level = {
  id: "qwen",
  bytes: 2_695_186_240,
  voices: [{ id: "qw_nora", name: "Nora", accent: "irish", speaker: "woman" }],
  voice: "qw_nora",
  marksWords: true,
  keepsUp: null,
  card: { fit: "well" },
  state: "absent",
};
const { state: _state, ...withCard } = characters;

const only = (level: Level, more: Partial<Quality> = {}): Quality => ({
  levels: [standard, level],
  using: "standard",
  next: null,
  goBackTo: null,
  gettingReady: null,
  standsIn: null,
  ...more,
});

/** The app on a computer whose sets of voices the test tells of. */
function startWith(quality: Quality, options: Parameters<typeof startApp>[0] = {}) {
  let tell: (quality: Quality) => void = () => undefined;
  const chooser = {
    state: vi.fn(async () => quality),
    onChange: (listener: (quality: Quality) => void) => {
      tell = listener;
      return () => undefined;
    },
    choose: vi.fn<QualityChooser["choose"]>(async () => undefined),
    stop: vi.fn<QualityChooser["stop"]>(async () => undefined),
    remove: vi.fn<QualityChooser["remove"]>(async () => undefined),
    sample: vi.fn<QualityChooser["sample"]>(async () => undefined),
    find: vi.fn<QualityChooser["find"]>(async () => undefined),
    stay: vi.fn<QualityChooser["stay"]>(async () => undefined),
  };
  const app = startApp({ fake: "desk", at: "/settings", quality: chooser, ...options });
  const told = async (next: Quality): Promise<void> => {
    await act(async () => tell(next));
    await act(() => new Promise((resolve) => setTimeout(resolve)));
  };
  return { ...app, chooser, told };
}

const section = () => screen.findByRole("region", { name: "Sets of voices" });
const parts = () => screen.getAllByRole("heading", { level: 2 }).map((title) => title.textContent);
const radio = (name: string) => screen.getByRole<HTMLInputElement>("radio", { name });
const button = (name: string | RegExp) => screen.queryByRole("button", { name });

test("says of each what it is, what it costs and whether this computer keeps up, before anything is fetched", async () => {
  const { chooser } = startWith(only(absent));
  const text = (await section()).textContent ?? "";
  expect(text).toContain("Comes with Read Aloud, and suits every computer.");
  expect(text).toContain("Twelve other voices. They read with more life in them,");
  expect(text).toContain("This computer keeps up with it well, also at 2×.");
  expect(text).toContain("This computer should keep up with it well, also at 2×.");
  expect(text).toContain("Get it (68 MB)");
  // An estimate is called one.
  expect(text).toContain("is an estimate, from how fast this computer speaks now.");
  expect(radio("Standard").checked).toBe(true);
  // It cannot be chosen by the arrow keys: that would begin to download it.
  expect(radio("Storyteller").disabled).toBe(true);
  expect(chooser.find).toHaveBeenCalledOnce();
  expect(chooser.choose).not.toHaveBeenCalled();
});

test("no words of the trade are on the page, in any state", async () => {
  const problem = { kind: "damaged", detail: "sha256" } as const;
  const app = startWith(only({ ...absent, keepsUp: null }));
  await section();
  for (const level of [
    absent,
    { ...teller, state: "fetching", doneBytes: 1 } as const,
    { ...teller, state: "stopped", doneBytes: 1, problem } as const,
    here,
    characters,
    { ...withCard, card: { fit: "no", why: "cannot-start", needsMb: 4500, hasMb: null }, state: "absent" } as const,
    { ...withCard, state: "stopped", doneBytes: 1, problem: { ...problem, kind: "card-trouble" } } as const,
  ]) {
    await app.told(only(level));
    const shown = document.body.innerHTML;
    expect(shown).not.toMatch(/\b(model|inference|GPU|Vulkan|Metal|driver|helper|engine|precision|bits?|quantized|cache|sha256)\b/i);
  }
});

test("is measured first where nothing is known of this computer", async () => {
  const unknown = { ...standard, keepsUp: null };
  const { told } = startWith({ ...only(absent), levels: [unknown, { ...absent, keepsUp: null }] });
  expect((await section()).textContent).toContain("Finding out how fast this computer is…");
  await told(only(absent));
  expect((await section()).textContent).not.toContain("Finding out");
});

test("one is fetched, can be stopped and carried on, and is used when it is here", async () => {
  const { chooser, told } = startWith(only(absent));
  await press("Get Storyteller");
  expect(chooser.choose).toHaveBeenCalledExactlyOnceWith("storyteller");
  const main = document.activeElement;

  await told(only({ ...teller, state: "fetching", doneBytes: 24_000_000 }, { next: "storyteller" }));
  const text = (await section()).textContent;
  expect(text).toContain("On its way: 24 of 68 MB. It is used as soon as it is here.");
  expect(screen.getByRole("progressbar", { name: "Getting Storyteller" }).getAttribute("aria-valuenow")).toBe("35");
  await press("Stop getting Storyteller");
  expect(chooser.stop).toHaveBeenCalledExactlyOnceWith("storyteller");

  await told(only({ ...teller, state: "stopped", doneBytes: 24_000_000, problem: null }));
  expect((await section()).textContent).toContain("24 of 68 MB are here.");
  expect(button("Remove Storyteller")).toBeTruthy();
  await press("Carry on getting Storyteller");
  expect(chooser.choose).toHaveBeenCalledTimes(2);

  await told(only(here, { using: "storyteller" }));
  expect(radio("Storyteller").checked).toBe(true);
  expect(status()).toBe("Storyteller is in use now");
  // It was the same button all the time, so that the keyboard does not lose it.
  if (main !== document.body) expect(main?.isConnected).toBe(true);
});

test("one that is here is chosen like a voice, and gets ready", async () => {
  const { chooser, told } = startWith(only(here));
  await section();
  await press("Storyteller", "radio");
  expect(chooser.choose).toHaveBeenCalledExactlyOnceWith("storyteller");
  await told(only(here, { next: "storyteller" }));
  expect(radio("Storyteller").checked).toBe(true);
  expect((await section()).textContent).toContain("Getting it ready…");
  expect(chooser.find).toHaveBeenCalledOnce();
  // What was an estimate of it can be measured when it is in use.
  await told(only(here, { using: "storyteller" }));
  expect(chooser.find).toHaveBeenCalledTimes(2);
});

test("what went wrong is said with what to do next", async () => {
  const { chooser, told } = startWith(only(absent));
  await press("Get Storyteller");
  const stopped = (kind: "offline" | "no-space" | "damaged", doneBytes: number) =>
    told(only({ ...teller, state: "stopped", doneBytes, problem: { kind, detail: "x" } }));
  await stopped("offline", 0);
  expect((await section()).textContent).toContain("Check that this computer is online.");
  expect(status()).toContain("It couldn’t be downloaded.");
  expect(button("Remove Storyteller"), "there is nothing of it here").toBeNull();
  await press("Try again to get Storyteller");
  expect(chooser.choose).toHaveBeenCalledTimes(2);
  await stopped("no-space", 9_000_000);
  expect((await section()).textContent).toContain("There isn’t enough free space for it (68 MB needed).");
  expect(button("Remove Storyteller")).toBeTruthy();
  await stopped("damaged", 0);
  expect((await section()).textContent).toContain("It was damaged, so it was thrown away.");
});

test("removing it asks first, and says what reads on", async () => {
  const { chooser, told } = startWith(only(here, { using: "storyteller" }));
  await section();
  expect(button("Remove Standard"), "it is always there").toBeNull();
  await press("Remove Storyteller");
  const question = within(screen.getByRole("dialog", { name: "Remove Storyteller from this computer?" }));
  expect(screen.getByRole("dialog").textContent).toContain("That gives back 68 MB.");
  expect(screen.getByRole("dialog").textContent).toContain("Reading goes on in Standard.");
  // First, so that a key pressed by accident keeps it.
  expect(question.getAllByRole("button")[0]?.textContent).toBe("Keep it");
  await press("Keep it");
  expect(chooser.remove).not.toHaveBeenCalled();
  await press("Remove Storyteller");
  await press("Remove");
  expect(chooser.remove).toHaveBeenCalledExactlyOnceWith("storyteller");
  await told(only(absent));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(said()).toContain("Removed: Storyteller");
  expect(said()).toContain("Standard is in use now");
});

test("one that something is still to be saved in is not removed, and the question says why", async () => {
  const { chooser } = startWith(only(here));
  chooser.remove.mockRejectedValue({ kind: "still-needed", detail: "x" });
  await press("Remove Storyteller");
  await press("Remove");
  expect(screen.getByRole("dialog").textContent).toContain("Something is still to be saved as MP3 with these voices.");
});

test("each can be heard, also before it is here", async () => {
  const { chooser, sample } = startWith(only(absent));
  await press("Play a sample of the Storyteller set");
  expect(chooser.sample).toHaveBeenCalledExactlyOnceWith("storyteller", undefined);
  await sample("storyteller");
  expect(button("Stop the sample of the Storyteller set")).toBeTruthy();
  // The voices have samples of their own.
  expect(button("Play a sample of Heart")).toBeTruthy();
});

test("every voice of a set can be heard before it is here", async () => {
  const { chooser, sample } = startWith(only(absent));
  await section();
  expect(screen.getByText("Hear its 2 voices")).toBeTruthy();
  await press("Play a sample of Edwin, in Storyteller");
  expect(chooser.sample).toHaveBeenCalledExactlyOnceWith("storyteller", "ph_edwin");
  await sample("storyteller/ph_edwin");
  expect(button("Stop the sample of Edwin, in Storyteller")).toBeTruthy();
  expect(button("Play a sample of the Storyteller set"), "it is another one").toBeTruthy();
  // Those of the set in use are in the list above.
  expect(button("Play a sample of Heart, in Standard")).toBeNull();
});

test("the set in use says who reads, and where its other voices are", async () => {
  const { told } = startWith(only(here));
  expect((await section()).textContent).toContain(
    "Heart reads. The other voices of this set are under Voice, above.",
  );
  await told(only(here, { using: "storyteller" }));
  const text = (await section()).textContent;
  expect(text).toContain("Hadley reads. The other voices of this set");
  expect(text).not.toContain("Heart reads");
  expect(button("Play a sample of Heart, in Standard")).toBeTruthy();
});

test("while the first voices are on their way there is nothing to choose yet", async () => {
  const setup = { state: "downloading", doneBytes: 1, totalBytes: 99_000_000 } as const;
  const { chooser } = startWith(only(absent), { setup });
  expect((await section()).textContent).toContain("once the voices are here");
  expect(button("Get Storyteller")).toBeNull();
  expect(chooser.find).not.toHaveBeenCalled();
});

test("on a phone there is no such choice", async () => {
  startApp({ fake: "desk", at: "/settings", quality: null });
  await screen.findByRole("region", { name: "Voice" });
  expect(screen.queryByRole("region", { name: "Sets of voices" })).toBeNull();
});

const player = () => screen.getByRole("region", { name: "Player" });

test("the player says when this computer does not keep up, and leads back", async () => {
  const using: Quality = { ...only({ ...detail, state: "here" }), using: "better" };
  const { chooser, told, playback } = startWith(using, { at: "/" });
  await screen.findByRole("button", { name: "Play" });
  await playback({ state: "playing", ...spoken(5) });
  expect(player().textContent).not.toContain("keep up");
  await told({ ...using, goBackTo: "standard" });
  await playback({ state: "preparing", ...place(6) });
  expect(player().textContent).toContain("This computer doesn’t keep up with Standard in full detail.");
  await press("Go back to Standard");
  expect(chooser.choose).toHaveBeenCalledExactlyOnceWith("standard");
  // On a computer that is this slow it takes some seconds.
  await told({ ...using, goBackTo: "standard", next: "standard" });
  expect(player().textContent).toContain("Going back to Standard…");
  expect(button("Go back to Standard")).toBeNull();
  await told(only(here));
  expect(player().textContent).not.toContain("keep up");
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Pause" }));
});

test("whoever would rather wait says so once", async () => {
  const using: Quality = {
    ...only({ ...detail, state: "here" }),
    using: "better",
    goBackTo: "standard",
  };
  const { chooser, told } = startWith(using, { at: "/" });
  await press("Stay with Standard in full detail");
  expect(chooser.stay).toHaveBeenCalledOnce();
  expect(chooser.choose).not.toHaveBeenCalled();
  await told({ ...using, goBackTo: null });
  expect(player().textContent).not.toContain("keep up");
});

test("a book is saved with the set that is in use, and the sheet says which one is replaced", async () => {
  const plan = {
    folder: { name: "Music", path: "/home/ruth/Music" },
    name: "Middlemarch",
    chapters: 86,
    there: 0,
    replaces: { files: 86, voices: ["af_heart"], levels: ["standard" as const] },
    voice: "af_heart",
    level: "better" as const,
    estimatedMs: 60_000,
    bytes: 1,
    takesMs: 1000,
    problem: null,
  };
  const app = startApp({ fake: "desk,better" });
  if (app.backend.saver === null) throw new Error("the computer saves");
  app.backend.saver.plan = async () => plan;
  await press(/^Rename, save or remove “Middlemarch”/);
  await press("Save as MP3");
  const sheet = await screen.findByRole("dialog");
  await within(sheet).findByText(/, of Standard in full detail\./);
  expect(sheet.textContent).toContain("The 86 files that are there are from Standard.");

  // One of another set is called by its name, also where that set is not in use.
  app.backend.saver.plan = async () => ({
    ...plan,
    replaces: { files: 86, voices: ["ph_edwin"], levels: ["storyteller" as const] },
  });
  await press("Cancel");
  await press(/^Rename, save or remove “Middlemarch”/);
  await press("Save as MP3");
  await within(await screen.findByRole("dialog")).findByText(/there are read by Edwin\./);
});

test("in the settings it comes after the voices, and before how words are said", async () => {
  startWith(only(absent));
  await section();
  expect(parts().slice(0, 4)).toEqual(["Voice", "Sets of voices", "How words are said", "Text size"]);
});

test("the player's list of voices ends with the way to the other sets", async () => {
  startWith(only(absent), { at: "/" });
  await press(/Voice$/);
  const list = screen.getByRole("dialog", { name: "Voice" });
  await press("More voices", "link");
  expect(list.isConnected, "the list has closed").toBe(false);
  const title = await screen.findByRole("heading", { name: "Sets of voices" });
  expect(document.activeElement).toBe(title);
});

test("on a phone the player's list has no such way", async () => {
  startApp({ fake: "desk", quality: null });
  await press(/Voice$/);
  expect(screen.queryByRole("link", { name: "More voices" })).toBeNull();
});

test("a set that needs a graphics card says what to expect, and is only offered where there is one", async () => {
  const { chooser, told } = startWith(only(characters));
  const text = async () => (await section()).textContent;
  expect(await text()).toContain("Should run well on this computer’s graphics card.");
  expect(await text()).toContain("Get it (2.7 GB)");
  await told(only({ ...characters, card: { fit: "perhaps" } }));
  expect(await text()).toContain("May be too slow on this computer’s graphics card. You can try.");
  await press("Get Characters");
  expect(chooser.choose).toHaveBeenCalledExactlyOnceWith("qwen");

  const no = (why: "no-card" | "too-little-memory" | "older-system", hasMb: number | null = null) =>
    told(only({ ...characters, card: { fit: "no", why, needsMb: 4500, hasMb } }));
  await no("no-card");
  expect(await text()).toContain(
    "Needs a graphics card with 4.5 GB of memory. This computer has none that it could use.",
  );
  expect(button("Get Characters")).toBeNull();
  expect(button("Play a sample of the Characters set"), "it can be heard all the same").toBeTruthy();
  await no("too-little-memory", 4096);
  expect(await text()).toContain("Needs a graphics card with 4.5 GB of memory. This computer’s has 4 GB.");
  await no("older-system");
  expect(await text()).toContain("Needs a newer version of macOS: 13.3 or later.");
  await told(only({ ...characters, card: { fit: "looking" } }));
  expect(await text()).toContain("Looking at this computer’s graphics card…");
  expect(button("Get Characters")).toBeNull();

  // What was heard of it counts more than what its card promised.
  const keepsUp = { normal: "just", double: "not", measured: true } as const;
  await told(only({ ...withCard, keepsUp, state: "here" }, { using: "qwen" }));
  expect(await text()).toContain("This computer keeps up with it at normal speed, but not at 2×.");
  expect(await text()).not.toContain("Should run well");
});

test("a large download is told in gigabytes", async () => {
  const { told } = startWith(only({ ...withCard, state: "fetching", doneBytes: 1_200_000_000 }));
  expect((await section()).textContent).toContain("On its way: 1.2 of 2.7 GB.");
  await told(only({ ...withCard, state: "stopped", doneBytes: 1_200_000_000, problem: null }));
  expect((await section()).textContent).toContain("1.2 of 2.7 GB are here.");
});

test("a part of a set whose card has gone can only be removed", async () => {
  const card = { fit: "no", why: "no-card", needsMb: 4500, hasMb: null } as const;
  const { told } = startWith(only({ ...withCard, card, state: "stopped", doneBytes: 9, problem: null }));
  await section();
  expect(button("Carry on getting Characters")).toBeNull();
  expect(button("Remove Characters")).toBeTruthy();
  // One that is here is tried all the same: the card may have come back.
  await told(only({ ...withCard, card, state: "here" }));
  expect(radio("Characters").disabled).toBe(false);
});

test("the first time that voices are got ready is said to be the only one that takes so long", async () => {
  const { told } = startWith(only({ ...withCard, state: "here" }));
  await told(
    only({ ...withCard, state: "here" }, { next: "qwen", gettingReady: { level: "qwen", first: true } }),
  );
  expect((await section()).textContent).toContain(
    "Getting it ready… This first time it can take half a minute.",
  );
});

test("whoever waits for voices that take a while to begin is told so in the player", async () => {
  const using: Quality = {
    ...only({ ...withCard, state: "here" }, { using: "qwen" }),
    gettingReady: { level: "qwen", first: false },
  };
  const { told, playback } = startWith(using, { at: "/" });
  await screen.findByRole("button", { name: "Play" });
  await playback({ state: "playing", ...spoken(5) });
  expect(player().textContent, "nobody waits").not.toContain("getting ready");
  await playback({ state: "preparing", ...place(6) });
  expect(player().textContent).toContain("The voices are getting ready.");
  expect(player().textContent).not.toContain("This first time");
  await told({ ...using, gettingReady: { level: "qwen", first: true } });
  expect(player().textContent).toContain("This first time it can take half a minute.");
  await told({ ...using, gettingReady: null });
  expect(player().textContent).not.toContain("The voices are getting ready.");
});

test("when the card has gone the player says who reads now and why, and leads back", async () => {
  const standsIn = { level: "qwen", problem: { kind: "no-card", detail: "vk::Error" } } as const;
  const now = only({ ...withCard, state: "here" }, { standsIn });
  const { chooser, told } = startWith(now, { at: "/" });
  await screen.findByRole("button", { name: "Play" });
  const says =
    "This computer’s graphics card can’t be found just now, and Characters needs it. Standard reads on.";
  expect(player().textContent).toContain(says);
  expect(said()).toContain(says);
  expect(document.body.innerHTML).not.toContain("vk::Error");
  await press("Try Characters again");
  expect(chooser.choose).toHaveBeenCalledExactlyOnceWith("qwen");
  await told({ ...now, next: "qwen" });
  expect(player().textContent).toContain("Getting Characters ready…");
  const busy = { ...standsIn, problem: { ...standsIn.problem, kind: "card-busy" } } as const;
  await told({ ...now, standsIn: busy });
  expect(player().textContent).toContain("Something else is using the graphics card, a game perhaps,");
  await press("Stay with Standard");
  expect(chooser.stay).toHaveBeenCalledOnce();
  await told({ ...now, standsIn: null });
  expect(player().textContent).not.toContain("graphics card");
});
