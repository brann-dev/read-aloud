import { expect, test, vi } from "vitest";

import { comeIn, kindOf } from "./pairing";

const IPHONE = {
  userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 Safari/604.1",
  maxTouchPoints: 5,
};

function phone(hash: string, answers: (number | Error)[]) {
  const replaceState = vi.fn();
  const page = { location: { hash, pathname: "/" }, history: { replaceState } } as unknown as Window;
  const send = vi.fn(async (..._what: Parameters<typeof fetch>) => {
    const answer = answers.shift();
    if (typeof answer !== "number") throw answer ?? new Error("nothing more was to be asked");
    return new Response(null, { status: answer });
  });
  return { replaceState, send, come: () => comeIn(page, send, IPHONE) };
}

const asked = ({ send }: ReturnType<typeof phone>) => send.mock.calls.map(([to]) => to);

test("the code is taken out of the address and exchanged", async () => {
  const here = phone("#pair=0123abcd", [401, 204]);
  await here.come();
  expect(here.replaceState).toHaveBeenCalledExactlyOnceWith(null, "", "/");
  expect(asked(here)).toEqual(["/api/setup", "/pair"]);
  const sent = here.send.mock.calls[1]?.[1];
  expect(sent?.body).toBe(JSON.stringify({ code: "0123abcd", kind: "iphone" }));
});

test("a phone that is in already does not use up a code", async () => {
  const here = phone("#pair=0123abcd", [200]);
  await here.come();
  expect(asked(here)).toEqual(["/api/setup"]);
  expect(here.replaceState).toHaveBeenCalled();
});

test("an address of a page is no code, and stays", async () => {
  const here = phone("#/read/5", [200]);
  await here.come();
  expect(here.replaceState).not.toHaveBeenCalled();
});

test("why it was not let in is told apart", async () => {
  await expect(phone("#pair=0123", [401, 403]).come()).rejects.toMatchObject({ why: "old-code" });
  await expect(phone("", [401]).come()).rejects.toMatchObject({ why: "unknown" });
  await expect(phone("", [new TypeError("Failed to fetch")]).come()).rejects.toMatchObject({ why: "gone" });
  await expect(phone("#pair=0123", [401, new TypeError("gone")]).come()).rejects.toMatchObject({ why: "gone" });
});

test("a phone is called what it is", () => {
  const mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Safari/605.1.15";
  const android = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/143.0.0.0 Mobile Safari/537.36";
  expect(kindOf(IPHONE)).toBe("iphone");
  expect(kindOf({ userAgent: mac, maxTouchPoints: 5 })).toBe("ipad");
  expect(kindOf({ userAgent: mac, maxTouchPoints: 0 })).toBe("other");
  expect(kindOf({ userAgent: android, maxTouchPoints: 5 })).toBe("android");
});
