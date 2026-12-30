// Shows the state named in the address (?state=NAME) in the theme named there (?theme=dark|light).
(() => {
  const query = new URLSearchParams(location.search);
  const theme = query.get("theme");
  if (theme === "dark" || theme === "light") document.documentElement.dataset.theme = theme;

  const states = [...document.querySelectorAll("template[data-state]")];
  if (!states.length) return;
  const shown = states.find((t) => t.dataset.state === query.get("state")) || states[0];
  document.body.append(shown.content.cloneNode(true));
  document.title = `${shown.dataset.title} · ${document.title}`;

  // The view follows the voice: the spoken sentence sits a little above the middle.
  const scroller = document.querySelector(".page .scroll");
  const spoken = scroller?.querySelector(".text .spoken");
  if (spoken) {
    const top = spoken.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
    if (top > scroller.clientHeight * 0.7) scroller.scrollTop = top - scroller.clientHeight * 0.4;
  }
  if (scroller?.querySelector(".the-end")) scroller.scrollTop = scroller.scrollHeight;

  // What a state is about, where that is further down the page.
  document.querySelector("[data-see]")?.scrollIntoView({ block: "center" });

  document.querySelector("[data-focus]")?.focus({ preventScroll: true });

  // Buttons that lead to another state, so that the flows can be clicked through.
  document.addEventListener("click", (event) => {
    const go = event.target.closest("[data-go]")?.dataset.go;
    if (go) location.href = go + (theme ? `&theme=${theme}` : "");
  });
})();
