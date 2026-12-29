// Shows the state and theme named in the address. Loaded in <head>, before anything is drawn.
//   data-when="a b"  the element is there only in states a and b
//   data-now="a b"   the sentence being spoken in states a and b
//   data-go="..."    a press leads to that state, or to that page, in the same theme

const root = document.documentElement;
const asked = new URLSearchParams(location.search);
const state = asked.get("state") || root.dataset.state;
const theme = asked.get("theme");
const has = (list) => list.split(" ").includes(state);

root.dataset.state = state;
if (theme) root.dataset.theme = theme;

document.addEventListener("DOMContentLoaded", () => {
  for (const el of document.querySelectorAll("[data-when]")) el.hidden = !has(el.dataset.when);
  for (const el of document.querySelectorAll("[data-still-when]")) el.inert = has(el.dataset.stillWhen);
  for (const el of document.querySelectorAll("[data-open-when]")) {
    el.setAttribute("aria-expanded", has(el.dataset.openWhen));
  }
  for (const el of document.querySelectorAll("[data-go]")) {
    el.addEventListener("click", (event) => {
      event.preventDefault();
      const [page, name] = el.dataset.go.includes(".html") ? el.dataset.go.split("?state=") : ["", el.dataset.go];
      location.href = `${page}?state=${name}${theme ? `&theme=${theme}` : ""}`;
    });
  }
  document.querySelector("[data-focus]:not([hidden] *)")?.focus();

  const text = document.querySelector(".text");
  if (!text || text.closest("[hidden]")) return;

  const now = [...text.querySelectorAll("[data-now]")].find((el) => has(el.dataset.now));
  now?.setAttribute("aria-current", "true");
  root.classList.toggle("at-end", state === "finished");

  const settle = () => {
    if (now) {
      const rule = text.querySelector(".margin-rule");
      const box = now.getBoundingClientRect();
      rule.style.top = `${box.top - text.getBoundingClientRect().top}px`;
      rule.style.height = `${box.height}px`;
    }
    follow(text.closest(".reader"), now);
    titleInHeader();
  };
  const reader = text.closest(".reader");
  const titleInHeader = () => root.classList.toggle("scrolled", reader.scrollTop > 90);
  settle();
  addEventListener("resize", settle);
  reader.addEventListener("scroll", titleInHeader);
});

// The page stays still while the voice goes down it, and moves only when the voice gets to
// the last quarter: a page that creeps along with every sentence is tiring to read from.
function follow(reader, now) {
  reader.scrollTop = 0;
  if (state === "finished") reader.scrollTop = reader.scrollHeight;
  if (!now) return;
  const slip = document.querySelector(".slip:not([hidden])")?.getBoundingClientRect();
  const foot = document.querySelector(".foot").getBoundingClientRect().top;
  const top = document.querySelector(".top").getBoundingClientRect().bottom;
  const bottom = slip && slip.width >= innerWidth - 1 ? slip.top : foot;
  const box = now.getBoundingClientRect();
  if (box.bottom < top + (bottom - top) * 0.75) return;
  const line = parseFloat(getComputedStyle(now).lineHeight);
  // It lands on a whole line, so that none is cut through under the header.
  const start = now.closest(".text").getBoundingClientRect().top - top;
  const lines = Math.round((box.top - top - (bottom - top) * 0.3 - start) / line);
  reader.scrollTop = Math.max(0, start + lines * line);
}
