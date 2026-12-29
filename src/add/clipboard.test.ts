import { expect, test } from "vitest";

import { toAddress, whatIsPasted } from "./clipboard";

test("an address by itself is a link, and everything else a text", () => {
  expect(whatIsPasted(" https://example.org/a?b=c\n")).toEqual({
    way: "link",
    link: "https://example.org/a?b=c",
  });
  expect(whatIsPasted("www.example.org")).toEqual({ way: "link", link: "www.example.org" });
  for (const text of ["See https://example.org/a", "example.org", "Hello.", "https://a.org b"]) {
    expect(whatIsPasted(text)).toEqual({ way: "text", text });
  }
  expect(whatIsPasted(" \n\t")).toBeNull();
});

test("what is typed for a link may leave out its beginning", () => {
  expect(toAddress(" example.org/a ")).toBe("https://example.org/a");
  expect(toAddress("http://example.org")).toBe("http://example.org");
});

test("what is no address of a page is refused before anything is asked for", () => {
  const typed = ["", "hello", "two words", "https://", "ftp://example.org/a", "file:///etc/hosts", "a@"];
  for (const text of typed) expect(toAddress(text)).toBeNull();
});
