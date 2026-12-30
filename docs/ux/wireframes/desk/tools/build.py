#!/usr/bin/env python3
"""Writes first-run.html, add.html, player.html, save.html, sets.html, words.html and index.html of the
"desk" direction.

The pages share one frame (library column, page, player bar), so the frame is
written once here. Each state is a <template> in its page; state.js shows the one named
in the address. Run: python3 tools/build.py
"""
import random
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent

# ---------------------------------------------------------------- icons

ICONS = """
<svg width="0" height="0" class="sprite" aria-hidden="true" focusable="false">
  <symbol id="i-play" viewBox="0 0 24 24"><path d="M7.5 4.6v14.8a.9.9 0 0 0 1.4.8l11-7.4a.95.95 0 0 0 0-1.6l-11-7.4a.9.9 0 0 0-1.4.8z" fill="currentColor"/></symbol>
  <symbol id="i-pause" viewBox="0 0 24 24"><rect x="6" y="4.5" width="4.4" height="15" rx="1" fill="currentColor"/><rect x="13.6" y="4.5" width="4.4" height="15" rx="1" fill="currentColor"/></symbol>
  <symbol id="i-back" viewBox="0 0 24 24"><path d="M14.5 5.5 8 12l6.5 6.5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></symbol>
  <symbol id="i-prev" viewBox="0 0 28 24"><path d="M12.5 5 5.5 12l7 7M6 12h17" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></symbol>
  <symbol id="i-next" viewBox="0 0 28 24"><path d="M15.5 5l7 7-7 7M22 12H5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></symbol>
  <symbol id="i-again" viewBox="0 0 24 24"><path d="M5.2 9.5A7.5 7.5 0 1 1 4.5 13M5 4.5v5h5" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/></symbol>
  <symbol id="i-plus" viewBox="0 0 24 24"><path d="M12 5v14M5 12h14" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/></symbol>
  <symbol id="i-check" viewBox="0 0 24 24"><path d="M5 12.5 10 17.5 19.5 7" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></symbol>
  <symbol id="i-close" viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></symbol>
  <symbol id="i-alert" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="currentColor"/><path d="M12 6.8v6.4M12 16.9v.1" fill="none" stroke="var(--on-alert)" stroke-width="2.4" stroke-linecap="round"/></symbol>
  <symbol id="i-paper" viewBox="0 0 24 24"><path d="M6 3h8.5L19 7.5V21H6zM14 3v5h5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></symbol>
  <symbol id="i-pointer" viewBox="0 0 24 24"><path d="M5 3l14 8.5-6.3 1.3L9.5 19z" fill="var(--ink)" stroke="var(--page)" stroke-width="1.5" stroke-linejoin="round"/></symbol>
</svg>
"""


def icon(name, cls=""):
    return f'<svg class="icon {cls}" viewBox="0 0 24 24" aria-hidden="true"><use href="#i-{name}"/></svg>'


BARS = '<span class="bars" aria-hidden="true"><i></i><i></i><i></i></span>'
WORDMARK = '<span class="wordmark">Read <mark>Aloud</mark></span>'

# ---------------------------------------------------------------- library column


def row(title, frm, length, status, done=0.0, open_=False, playing=False, finished=False, go="", reading=False,
        acts=""):
    cls = " ".join(c for c, on in (("is-open", open_), ("is-playing", playing), ("is-finished", finished),
                                   ("is-reading", reading)) if on)
    mark = f'<span class="disc-mark">{BARS}</span>' if playing else ""
    current = ' aria-current="true"' if open_ else ""
    goto = f' data-go="{go}"' if go else ""
    return f"""
        <li class="row {cls}">
          <button class="row-main"{current}{goto}>
            {mark}<span class="line"><span class="row-title">{title}</span><span class="row-length">{length}</span></span>
            <span class="line"><span class="row-from">{frm}</span><span class="row-status">{status}</span></span>
          </button>{acts}
          <span class="rule" style="--done:{done:.3f}"></span>
        </li>"""


def failed(title, frm, message, buttons):
    acts = "".join(f'<button class="btn small"{g}>{b}</button>' for b, g in buttons)
    return f"""
        <li class="row is-failed">
          <div class="row-main">
            <span class="line"><span class="row-title">{title}</span><span class="row-from">{frm}</span></span>
          </div>
          <p class="row-message">{icon("alert")}<span>{message}</span></p>
          <div class="row-actions">{acts}</div>
          <span class="rule" style="--done:0"></span>
        </li>"""


LIGHT = "The Lighthouse Keeper’s Notebook"
KNIFE = "How to Sharpen a Chef’s Knife"


def lighthouse(status="2 min left", done=.67, **k):
    return row(LIGHT, "Pasted text", "6 min", status, done, **k)


def rest(middlemarch_plays=False, middlemarch_open=False, acts=""):
    return (
        row(KNIFE, "seriouseats.com", "11 min", "Not started")
        + row("Middlemarch", "EPUB, George Eliot", "31 h 20 min",
              "Playing, chapter 4 of 86" if middlemarch_plays else "Chapter 4 of 86", .034,
              playing=middlemarch_plays, open_=middlemarch_open, acts=acts)
        + row("Tenancy agreement 2026", "PDF", "24 min", "Finished", 1, finished=True)
        + row("Notes for Saturday", "Word", "3 min", "Not started")
    )


def library(rows="", add=True, hint="or drop a file anywhere", empty="", foot=""):
    addbtn = (f'<button class="btn add" data-go="add.html?state=sheet">{icon("plus")}Add</button>'
              f'<p class="hint">{hint}</p>') if add else ""
    if rows:
        body = f'<ul class="rows" role="list">{rows}\n      </ul>'
    else:
        body = f'<div class="blank"><p>{empty}</p><i></i><i></i><i></i><i></i></div>'
    return f"""
    <nav class="library" aria-label="Library">
      <header class="library-head">{WORDMARK}{addbtn}</header>
      <div class="library-scroll">{body}</div>{foot}
    </nav>"""


# ---------------------------------------------------------------- player bar

random.seed(4)


def chapter_ticks():
    """86 chapters of uneven length, the fourth one starting a little before 3.4 %."""
    sizes = [.8, 1.0, 1.05] + [random.uniform(.55, 1.6) for _ in range(83)]
    total, at, out = sum(sizes), 0, []
    for s in sizes[:-1]:
        at += s
        out.append(at / total * 100)
    return out


MIDDLEMARCH_TICKS = chapter_ticks()
PARAGRAPHS = [22.0, 60.0]


def strip(pos, ready, ticks, text, label="Place in the text"):
    marks = "".join(f'<i style="left:{t:.2f}%"></i>' for t in ticks)
    many = " many" if len(ticks) > 20 else ""
    return (f'<div class="strip" role="slider" tabindex="0" aria-label="{label}" aria-valuemin="0" aria-valuemax="100" '
            f'aria-valuenow="{pos:.0f}" aria-valuetext="{text}" style="--at:{pos}%;--upto:{ready}%">'
            f'<span class="ticks{many}" aria-hidden="true">{marks}</span><span class="ready"></span><span class="gone"></span>'
            f'<span class="head"></span></div>')


def bar(title, sub, pos, ready, ticks, time, mode="playing", speed="1×", voice="Heart", sleep="Off",
        opened="", title_go="", pop=""):
    """mode: playing, catching, almost, again"""
    glyph, name, ring, dis = {
        "playing": ("pause", "Pause", "", ""),
        "catching": ("pause", "Pause", '<svg class="ring turning" viewBox="0 0 72 72" aria-hidden="true"><circle cx="36" cy="36" r="33.5"/><circle class="arc" cx="36" cy="36" r="33.5" pathLength="100" stroke-dasharray="28 72"/></svg>', ""),
        "almost": ("play", "Play", '<svg class="ring" viewBox="0 0 72 72" aria-hidden="true"><circle cx="36" cy="36" r="33.5"/><circle class="arc" cx="36" cy="36" r="33.5" pathLength="100" stroke-dasharray="87 13"/></svg>', ' aria-disabled="true"'),
        "again": ("again", "Listen again", "", ""),
    }[mode]
    slot = {
        "playing": f'<p class="time" id="slot">{time}</p>',
        "catching": '<p class="time says" id="slot" role="status">Catching up…</p>',
        "almost": '<p class="time says" id="slot" role="status">Almost ready: 80 of 92 MB</p>',
        "again": f'<p class="time" id="slot">{time}</p>',
    }[mode]
    go = f' data-go="{title_go}"' if title_go else ""

    def opt(key, val, cap, target):
        exp = "true" if opened == key else "false"
        return (f'<button class="opt" aria-haspopup="dialog" aria-expanded="{exp}" data-go="{target}">'
                f'<span class="opt-value">{val}</span><span class="opt-name">{cap}</span></button>')

    voice_go = "player.html?state=playing" if opened == "voice" else "player.html?state=voice"
    sleep_go = "player.html?state=playing" if opened == "sleep" else "player.html?state=sleep"
    return f"""
    <section class="bar mode-{mode}" aria-label="Player">
      {strip(pos, ready, ticks, time)}
      <button class="now"{go} aria-label="{title}, {sub}. Show the text">
        <span class="now-title">{title}</span><span class="now-sub">{sub}</span>
      </button>
      <div class="transport">
        <button class="step">{icon("prev")}<span>Back a sentence</span></button>
        <div class="centre">
          <button class="play" aria-label="{name}" aria-describedby="slot"{dis}>{ring}{icon(glyph)}</button>
          {slot}
        </div>
        <button class="step">{icon("next")}<span>Skip a sentence</span></button>
      </div>
      <div class="options">
        {opt("speed", speed, "Speed", "")}
        {opt("voice", voice, "Voice", voice_go)}
        {opt("sleep", sleep, "Sleep timer", sleep_go)}
      </div>
      {pop}
    </section>"""


def middlemarch_bar():
    return bar("Middlemarch", "Chapter 4 of 86", 3.4, 4.3, MIDDLEMARCH_TICKS, "1 h 4 min · 30 h 16 min left")


def quiet_bar(text, pct=None, cls=""):
    """The foot of the window before there is anything to play."""
    fill = ""
    if pct is not None:
        fill = (f'<div class="strip loading" role="progressbar" aria-label="Voices" aria-valuemin="0" aria-valuemax="92" '
                f'aria-valuenow="{pct}" style="--at:{pct / 92 * 100:.1f}%"><span class="gone"></span></div>')
    return f"""
    <section class="bar quiet {cls}" aria-label="Player">
      {fill}<p class="quiet-line" role="status">{text}</p>
    </section>"""


# ---------------------------------------------------------------- the page

P1 = ["The lighthouse at the end of the bay had not been lit for forty years, but the town still set its clocks by it.",
      "Every evening at six, somebody would look up at the dark lantern room and say that it was nearly time for supper.",
      "Nobody remembered who had started the habit."]
P2 = ["When the harbour board finally voted to sell the tower, in the spring of 1987, the price they asked was 12,500 pounds, which was more than most people in the town earned in a year and less than the roof alone would cost to mend.",
      "A retired schoolteacher bought it.",
      "She had never been inside, and she told the newspaper that she did not intend to live there.",
      "What she wanted, she said, was to climb the stairs once a week and see whether the sea looked any different from the top."]
P3 = ["It did, of course.",
      "From the gallery you could see the weather coming an hour before it arrived, and the fishing boats looked like something a child had left on a blue carpet.",
      "She began to keep a notebook: the colour of the water, the direction of the wind, the number of gulls on the rail.",
      "After three years she had filled nineteen of them, and the town, which had laughed at first, had started to ask her whether it would rain on Saturday.",
      "She was right more often than the radio."]


def text(sentence=None, word=None, waiting=False):
    out = []
    for p in (P1, P2, P3):
        parts = []
        for s in p:
            if s == sentence:
                inner = s.replace(word, f'<mark class="word">{word}</mark>', 1) if word else s
                parts.append(f'<span class="s spoken{" waiting" if waiting else ""}" aria-current="true">{inner}</span>')
            else:
                parts.append(f'<span class="s">{s}</span>')
        out.append("<p>" + " ".join(parts) + "</p>")
    return "\n          ".join(out)


def sizes(now=2):
    names = ["Small", "Medium", "Large", "Largest"]
    return ('<div class="sizes" role="group" aria-label="Text size">' + "".join(
        f'<button class="size s{i + 1}" aria-label="{n} text" aria-pressed="{"true" if i + 1 == now else "false"}">A</button>'
        for i, n in enumerate(names)) + "</div>")


def document(title, sub, body, lead="", chapters=False, after=""):
    chap = '<button class="btn quiet-btn chapters">Chapters</button>' if chapters else ""
    return f"""
    <main class="page" aria-label="{title}">
      <header class="page-head">
        <button class="btn quiet-btn to-library" data-go="add.html?state=library">{icon("back")}Library</button>
        <span class="grow"></span>{chap}{sizes()}
      </header>
      <div class="scroll">
        <article class="text">
          <h1>{title}</h1>
          <p class="source">{sub}</p>
          {lead}
          {body}
          {after}
        </article>
      </div>
    </main>"""


def talk(body, cls=""):
    """The right-hand side doing the talking (first run)."""
    return f"""
    <main class="page talk {cls}">
      <div class="scroll"><div class="talk-in">{body}</div></div>
    </main>"""


# ---------------------------------------------------------------- voices

VOICES = [("Heart", "Warm, unhurried, American"), ("Emma", "Calm, clear, British"), ("Michael", "Steady, low, American"),
          ("Bella", "Bright, lively, American"), ("George", "Measured, a storyteller, British"),
          ("Nicole", "Soft, close, quiet")]


def voices(playing=None, now=None):
    out = []
    for i, (n, d) in enumerate(VOICES):
        on = n == playing
        note = "Playing" if on else ("Reading now" if n == now else "")
        disc = BARS if on else icon("play")
        out.append(f"""
          <li class="voice{" is-sampling" if on else ""}">
            <label><input type="radio" name="voice" value="{n}"{" checked" if i == 0 else ""}>
              <span class="voice-play">{disc}</span>
              <span class="voice-name">{n}</span><span class="voice-how">{d}</span>
              <span class="voice-note">{note}</span><span class="voice-check">{icon("check")}</span>
            </label>
            <span class="rule" style="--done:{.45 if on else 0}"></span>
          </li>""")
    return f'<ul class="voices" role="radiogroup" aria-label="Voices">{"".join(out)}\n        </ul>'


# ---------------------------------------------------------------- putting it together


def desk(pane, lib, page, foot, over=""):
    return f"""
  <div class="desk pane-{pane}">{lib}{page}{over}{foot}
  </div>"""


EMPTY = "What you add will be listed here."


def first_run():
    welcome = desk("page", library(add=False, empty=EMPTY), talk(f"""
        <p class="kicker">Read Aloud</p>
        <h1 class="spoken-line"><span class="spoken">Listen to <mark class="word">anything</mark> you’d rather not read.</span></h1>
        <p class="reassure">Everything stays on this computer.</p>
        <button class="btn main big" data-go="first-run.html?state=voices" data-focus>Get started</button>
        <p class="small">Sets up the voices first: 92 MB, about a minute.</p>""", "welcome"),
                   quiet_bar("What you are listening to will play here.", cls="empty"))

    pick = desk("page", library(add=False, empty=EMPTY), talk(f"""
        <h1>Pick a voice</h1>
        <p class="lede">Press one to hear it. You can change it later.</p>
        {voices(playing="Heart")}
        <button class="btn main big" data-go="first-run.html?state=add">Use this voice</button>""", "pick"),
                quiet_bar("Getting the voices ready: 38 of 92 MB", 38))

    add = desk("page", library(add=False, empty=EMPTY), talk(f"""
        <h1>What would you like to hear?</h1>
        <div class="dropzone">
          <p class="drop-words">Drop a file here</p>
          <button class="btn main big" data-go="first-run.html?state=almost-ready">Choose a file</button>
          <p class="small">PDF, EPUB, Word, Markdown and text files</p>
        </div>
        <ul class="ways" role="list">
          <li><button data-go="add.html?state=sheet"><b>Paste text</b><span>A letter, an email, a recipe</span></button></li>
          <li><button data-go="add.html?state=link"><b>Paste a link</b><span>An article on the web</span></button></li>
          <li><button data-go="first-run.html?state=almost-ready"><b>Try a short story</b><span>It comes with the app</span></button></li>
        </ul>""", "first-add"),
               quiet_bar("Getting the voices ready: 61 of 92 MB", 61))

    almost = desk("page", library(lighthouse("Not started", 0, open_=True)),
                  document(LIGHT, "Pasted text · 6 min", text(P1[0])),
                  bar(LIGHT, "Pasted text", 0, 0, PARAGRAPHS, "0:00 · 6 min left", mode="almost"))

    offline = desk("page", library(add=False, empty=EMPTY), talk(f"""
        <div role="alert">
          <h1>{icon("alert")}The voices couldn’t be downloaded.</h1>
          <p class="reassure">Check that this computer is online.</p>
        </div>
        <button class="btn main big" data-go="first-run.html?state=voices" data-focus>Try again</button>""", "welcome offline"),
                   quiet_bar("Voices: 0 of 92 MB", 0))
    return [("welcome", "Welcome", welcome), ("voices", "Pick a voice", pick), ("add", "Add the first thing", add),
            ("almost-ready", "Almost ready", almost), ("no-internet", "No internet", offline)]


def not_playing_lead():
    return f"""<div class="lead">
            <button class="btn main" data-go="player.html?state=playing">{icon("play")}Listen to this</button>
            <span>Middlemarch will keep its place.</span>
          </div>"""


def sheet(kind):
    def tab(key, label, go):
        return (f'<button role="tab" aria-selected="{"true" if key == kind else "false"}" data-go="{go}">{label}</button>')
    if kind == "text":
        pasted = LIGHT + "\n\n" + "\n\n".join(" ".join(p) for p in (P1, P2, P3))
        body = f"""
        <label class="field tall"><span>Text</span><textarea data-focus spellcheck="false">{pasted}</textarea></label>
        <label class="field"><span>Title</span><input type="text" value="{LIGHT}"></label>"""
        go = "player.html?state=playing"
    else:
        body = """
        <label class="field"><span>Link</span><input type="url" data-focus value="https://example.com/when-to-plant-tomatoes"></label>
        <p class="small">The article on that page is added, without the menus and adverts.</p>"""
        go = "add.html?state=reading-in"
    return f"""
    <section class="sheet sheet-{kind}" role="dialog" aria-modal="true" aria-labelledby="sheet-h">
      <header class="sheet-head"><h1 id="sheet-h">What would you like to hear?</h1>
        <button class="btn quiet-btn" data-go="add.html?state=library">Cancel</button></header>
      <div class="tabs" role="tablist" aria-label="Ways to add">
        {tab("file", "Choose a file", "")}{tab("text", "Paste text", "add.html?state=sheet")}{tab("link", "Paste a link", "add.html?state=link")}
      </div>
      <div class="sheet-body">{body}
        <button class="btn main big" data-go="{go}">Add</button>
      </div>
    </section>"""


def add_page():
    lib = library(lighthouse(open_=True, go="player.html?state=playing") + rest(middlemarch_plays=True))
    page = document(LIGHT, "Pasted text · 6 min", text(), lead=not_playing_lead())
    home = desk("library", lib, page, middlemarch_bar())

    blank = '<main class="page"></main>'
    paste = desk("library", library(rest(middlemarch_plays=True, middlemarch_open=True)), blank, middlemarch_bar(),
                 sheet("text"))
    link = desk("library", library(lighthouse(open_=True) + rest(middlemarch_plays=True)),
                page.replace("<main ", "<main inert ", 1), middlemarch_bar(),
                sheet("link"))

    boat = row("Three Men in a Boat", "EPUB, Jerome K. Jerome", "", "Reading it in…", open_=True, reading=True)
    ghost = ('<div class="ghost" aria-hidden="true">' + "".join(
        f'<i style="width:{w}%"></i>' for w in (100, 97, 99, 62)) + "<b></b>" + "".join(
        f'<i style="width:{w}%"></i>' for w in (98, 100, 95, 99, 38)) + "</div>")
    reading = desk("library", library(boat + lighthouse() + rest(middlemarch_plays=True)),
                   document("Three Men in a Boat", "EPUB, Jerome K. Jerome",
                            '<p class="reading" role="status"><b>Reading it in…</b> '
                            'You can press Play here as soon as the first page appears.</p>' + ghost),
                   middlemarch_bar())

    drop = desk("library", lib, page, middlemarch_bar(), f"""
    <div class="drop" role="status">
      <div class="drop-slot">It will go here</div>
      <div class="drop-say"><p class="drop-big">Drop to add</p>
        <p class="drop-kinds">PDF, EPUB, Word, Markdown and text files</p></div>
      <div class="held">{icon("pointer")}<span>{icon("paper")}Three Men in a Boat.epub</span></div>
    </div>""")

    errs = (failed("Scan0003", "PDF", "This PDF is made of pictures of pages. Reading those isn’t possible yet.",
                   [("Remove", "")])
            + failed("https://<wbr>example.com/<wbr>account/login", "Link",
                     "No article was found on that page. You can copy the text there and paste it instead.",
                     [("Paste text", ' data-go="add.html?state=sheet"'), ("Remove", "")]))
    errors = desk("library", library(errs + lighthouse(open_=True) + rest(middlemarch_plays=True)), page, middlemarch_bar())
    return [("library", "Library", home), ("sheet", "Add: paste text", paste), ("link", "Add: paste a link", link),
            ("reading-in", "Reading it in", reading), ("drop", "Drop to add", drop), ("errors", "Two that failed", errors)]


def player_page():
    spoken = P2[1]
    playing_text = document(LIGHT, "Pasted text · 6 min", text(spoken, "schoolteacher"))
    lib = library(lighthouse("Playing, 3 min 50 left", .361, open_=True, playing=True) + rest())
    args = dict(title=LIGHT, sub="Pasted text", pos=36.1, ready=60, ticks=PARAGRAPHS, time="2:10 · 3 min 50 left")
    playing = desk("page", lib, playing_text, bar(**args))

    catching = desk("page", library(lighthouse("Playing, 2 min 24 left", .6, open_=True, playing=True) + rest()),
                    document(LIGHT, "Pasted text · 6 min", text(P3[0], waiting=True)),
                    bar(LIGHT, "Pasted text", 60, 60, PARAGRAPHS, "3:36 · 2 min 24 left", mode="catching", speed="2×"))

    voice_pop = f"""
      <section class="pop pop-voice" role="dialog" aria-labelledby="pop-h">
        <header><h2 id="pop-h">Voice</h2><button class="x" aria-label="Close" data-go="player.html?state=playing">{icon("close")}</button></header>
        {voices(now="Heart")}
        <footer><button class="btn main" data-go="player.html?state=playing">Use this voice</button><p class="small">Changes from the next sentence.</p></footer>
      </section>"""
    voice = desk("page", lib, playing_text, bar(**args, opened="voice", pop=voice_pop))

    def choice(label, on=False, note=""):
        dis = ' disabled' if note else ''
        nt = f'<small>{note}</small>' if note else ""
        return (f'<li><label><input type="radio" name="sleep"{" checked" if on else ""}{dis}><span>{label}{nt}</span>'
                f'<span class="voice-check">{icon("check")}</span></label></li>')
    sleep_pop = f"""
      <section class="pop pop-sleep" role="dialog" aria-labelledby="pop-h">
        <header><h2 id="pop-h">Sleep timer</h2><button class="x" aria-label="Close" data-go="player.html?state=playing">{icon("close")}</button></header>
        <ul class="choices" role="radiogroup" aria-label="Stop after">
          {choice("Off", True)}{choice("15 minutes")}{choice("30 minutes")}{choice("45 minutes")}{choice("60 minutes")}{choice("End of chapter", note="This one has no chapters")}
        </ul>
        <footer><p class="small">The last minute fades out.</p></footer>
      </section>"""
    sleep = desk("page", lib, playing_text, bar(**args, opened="sleep", pop=sleep_pop))

    after = f"""<div class="the-end">
            <p class="end-words">The end.</p>
            <div class="end-actions"><button class="btn">{icon("again")}Listen again</button><button class="btn back-lib" data-go="add.html?state=library">Back to the library</button></div>
            <section class="next" aria-label="Next in the library">
              <p class="small">Next in the library</p>
              <p class="next-title">{KNIFE}</p>
              <p class="small">seriouseats.com · 11 min</p>
              <button class="btn main">{icon("play")}Listen to this</button>
            </section>
          </div>"""
    finished = desk("page", library(lighthouse("Finished", 1, open_=True, finished=True) + rest()),
                    document(LIGHT, "Pasted text · 6 min", text(), after=after),
                    bar(LIGHT, "Finished", 100, 100, PARAGRAPHS, "6:00 · finished", mode="again"))
    return [("playing", "Playing", playing), ("catching-up", "Catching up", catching), ("voice", "Voice picker", voice),
            ("sleep", "Sleep timer", sleep), ("finished", "Finished", finished)]


def save_page():
    """Middlemarch becomes 86 files while the Lighthouse is listened to."""
    text_page = document(LIGHT, "Pasted text · 6 min", text(P2[1], "schoolteacher"))
    player = bar(title=LIGHT, sub="Pasted text", pos=36.1, ready=60, ticks=PARAGRAPHS, time="2:10 · 3 min 50 left")
    playing = lighthouse("Playing, 3 min 50 left", .361, open_=True, playing=True)
    dots = """
          <div class="row-actions"><button class="btn small">Rename</button><button class="btn small" data-focus data-go="save.html?state=sheet">Save as MP3</button><button class="btn small">Remove</button></div>"""

    def foot(*lines):
        links = "".join(f'<a class="foot-link">{name}</a>' for name in ("Listen on my phone", "Settings"))
        return f"""
      <section class="savings" aria-label="Saving as MP3">{"".join(lines)}</section>{links}"""

    def saving(title, says, buttons="", done=None, cross=False, alert=False, more=""):
        fill = "" if done is None else f'<span class="rule saving-rule" style="--done:{done}"></span>'
        clear = f'<button class="x" aria-label="Clear {title} from this list">{icon("close")}</button>' if cross else ""
        mark = icon("alert") if alert else ""
        return f"""
        <div class="saving{"" if cross else " is-short"}">
          <div class="saving-what"><p class="saving-title">{title}</p>{clear}
            <p class="saving-says">{mark}<span>{says}</span></p>{more}</div>
          <div class="saving-acts">{buttons}</div>{fill}
        </div>"""

    def btn(label, go="", main=False):
        goto = f' data-go="save.html?state={go}"' if go else ""
        return f'<button class="btn {"main" if main else "small"}"{goto}>{label}</button>'

    def shown(foot_, over="", acts=""):
        return desk("library", library(playing + rest(acts=acts), foot=foot_), text_page, player, over)

    def ask(facts, says="", yes="Save", go="saving"):
        rows_ = "".join(f"<dt>{name}</dt><dd>{what}</dd>" for name, what in facts)
        return f"""
    <div class="veil"><section class="ask" role="dialog" aria-modal="true" aria-labelledby="ask-h">
      <h1 id="ask-h">Save “Middlemarch” as MP3</h1>
      <p>A folder “Middlemarch” with 86 files, one for each chapter.</p>
      <dl>{rows_}</dl>
      {says}
      <div class="ask-end">{btn("Cancel", "menu").replace("small", "")}<button class="btn main" data-focus data-go="save.html?state={go}">{yes}</button></div>
    </section></div>"""

    where = ("Where", '<b>Music</b> <small>/home/ruth/Music</small> <button class="btn small">Choose another folder</button>')
    reads = ("Voice", "Heart, at normal speed <small>The voice that is chosen in the player.</small>")
    size = ("Length", "31 h 20 min, about 1.4 GB")
    takes = ("Takes", "About 4 h <small>You can go on listening meanwhile. If you close Read Aloud, it carries on the next "
                      "time you open it.</small>")
    replace = ('<p class="ask-note">The 86 files that are there are read by Emma. They are replaced as soon as the first new '
               'one is ready.</p>')
    links_only = foot().replace('<section class="savings" aria-label="Saving as MP3"></section>', "")

    menu = shown(links_only, acts=dots)
    sheet_ = shown(links_only, ask([where, reads, size, takes]))
    again = shown(links_only, ask([where, reads, size, takes], replace, "Replace them"))
    going = shown(foot(
        saving("Middlemarch", "Saving chapter 3 of 86<br>About 4 h left", btn("Stop", "stopped"), done=.024),
        saving(KNIFE, "Comes next", btn("Stop"))))
    stopped = shown(foot(saving("Middlemarch", "Stopped. 12 of 86 chapters are saved.", btn("Carry on", "saving"), cross=True)))
    saved = shown(foot(saving(
        "Middlemarch", "Saved. 86 files, 31 h 20 min", btn("Show in folder"), cross=True,
        more='<p class="small">Copy the folder to your phone or music player to take it along.</p>')))
    full = shown(foot(saving(
        "Middlemarch", "There is no room left on that disk. The chapters that are whole are still there. Make some room, or "
        "choose another folder.", btn("Try again", "saving") + btn("Choose another folder", "sheet"), cross=True, alert=True)))
    return [("menu", "Where it is found", menu), ("sheet", "What will be made", sheet_), ("replace", "Another voice", again),
            ("saving", "Under way", going), ("stopped", "Stopped", stopped), ("saved", "Saved", saved),
            ("no-room", "No room left", full)]


STORYTELLERS = [("Edwin", "British man"), ("Hadley", "American woman"), ("Reuben", "British man"),
                ("Everly", "American woman"), ("Miles", "American man"), ("Bryony", "British woman"),
                ("Preston", "American man"), ("Imogen", "British woman"), ("Hugh", "British man"),
                ("Harper", "American woman"), ("Sterling", "American man"), ("Tilly", "British woman")]


def sets_page():
    """The sets of voices in Settings, the way there from the player, and the line when one is too slow."""
    links = "".join(f'<a class="foot-link">{name}</a>' for name in ("Listen on my phone", "Settings"))
    lib = library(lighthouse("Playing, 3 min 50 left", .361, playing=True) + rest(), foot=links)

    def player(voice="Heart"):
        return bar(title=LIGHT, sub="Pasted text", pos=36.1, ready=60, ticks=PARAGRAPHS, time="2:10 · 3 min 50 left",
                   voice=voice)

    def btn(label, go=""):
        goto = f' data-go="sets.html?state={go}"' if go else ""
        return f'<button class="btn small"{goto}>{label}</button>'

    def hear(names, playing=None):
        """The voices of a set that is not in use, each to be heard and nothing else."""
        return '<ul class="set-voices" role="list">' + "".join(
            f'<li><button class="set-hear{" is-on" if n == playing else ""}">{BARS if n == playing else icon("play")}'
            f'<span>{n}</span></button></li>' for n, _ in names) + "</ul>"

    def row_(name, about, fits, acts="", on=False, here=True, done=None, reads="", voices_=None, open_=False, see=False):
        fill = "" if done is None else f'<span class="rule level-rule" style="--done:{done}"></span>'
        off = "" if here else " disabled"
        its = ""
        if voices_:
            its = (f'<details class="its"{" open" if open_ else ""}><summary>Hear its {len(voices_)} voices</summary>'
                   f'{hear(voices_, "Hadley" if open_ else None)}</details>')
        reading = f'<p class="small">{reads}</p>' if reads else ""
        return f"""
          <li class="level"{" data-see" if see else ""}>
            <button class="voice-play" aria-label="Play a sample of {name}">{icon("play")}</button>
            <div class="level-what"><label><input type="radio" name="level"{" checked" if on else ""}{off}><span class="voice-name">{name}</span>
              <span class="voice-check">{icon("check")}</span></label>
              <p>{about}</p><p class="small">{fits}</p>{reading}{its}
              <div class="level-acts">{acts}</div>{fill}</div>
          </li>"""

    well = "This computer keeps up with it well, also at 2×."
    guess = "This computer should keep up with it well, also at 2×."
    slow = "This computer is probably too slow for it. The reading would stop again and again."
    reads = "{} reads. The other voices of this set are under Voice, above."
    first_twelve = VOICES + [("George", ""), ("Fable", ""), ("Lewis", ""), ("Puck", ""), ("Sarah", ""), ("Isabella", "")]

    def standard(on=True, fits=well, voice="Heart"):
        return row_("Standard", "Comes with Read Aloud, and suits every computer.", fits, on=on,
                    reads=reads.format(voice) if on else "", voices_=None if on else first_twelve)

    def detail(fits=guess, acts=None, **more):
        acts = btn("Get it (326 MB)") if acts is None else acts
        return row_("Standard in full detail", "The same voices in full detail. Standard is a smaller copy of them.", fits,
                    acts=acts, **{"here": False, **more})

    def teller(fits=guess, acts=None, **more):
        acts = btn("Get it (68 MB)", "on-its-way") if acts is None else acts
        return row_("Storyteller", "Twelve other voices. They read with more life in them, as somebody does who tells a story.",
                    fits, acts=acts, **{"here": False, "voices_": STORYTELLERS, **more})

    # The two that need a graphics card.
    runs = "Should run well on this computer’s graphics card."
    none = "Needs a graphics card with {} GB of memory. This computer has none that it could use."
    narrators = [("George", ""), ("Emma", ""), ("Charlotte", ""), ("James", "")]
    of_character = [(n, "") for n in ("Arthur", "Laurel", "Tom", "Nora", "Beatrice", "Angus", "Maeve", "Alfie", "Bram")]

    def audiobook(fits=runs, acts=None, **more):
        acts = btn("Get it (1.7 GB)") if acts is None else acts
        return row_("Audiobook", "Four voices that read as somebody does who reads books for a living.", fits, acts=acts,
                    **{"here": False, "voices_": narrators, **more})

    def characters(fits=runs, acts=None, **more):
        acts = btn("Get it (2.7 GB)") if acts is None else acts
        return row_("Characters", "Nine voices, each with a character of its own: an old storyteller, a Scotsman, a man from London.",
                    fits, acts=acts, **{"here": False, "voices_": of_character, **more})

    estimate = "What is said of a set that is not in use is an estimate, from how fast this computer speaks now."

    def shown(rows_, note="", over="", voice="Heart", list_="The twelve voices of Standard, as they are now.", foot=None):
        note = f'<p class="small">{note}</p>' if note else ""
        page = f"""
    <main class="page" aria-label="Settings">
      <div class="scroll"><section class="set">
        <h1>Settings</h1>
        <h2>Voice</h2>
        <p class="not-drawn">{list_}</p>
        <h2>Sets of voices</h2>
        <p class="small">Each set reads in a way of its own. Hear them, and take what you like to listen to.</p>
        <ul class="levels" role="radiogroup" aria-label="Sets of voices">{"".join(rows_)}
        </ul>{note}
        <h2>How words are said</h2>
      </section></div>
    </main>"""
        return desk("page", lib, page, foot or player(voice), over)

    in_use = dict(on=True, here=True, fits=well, voices_=None, reads=reads.format("Edwin"), acts=btn("Remove", "remove"))
    edwin = dict(voice="Edwin", list_="The twelve voices of Storyteller: Edwin, Hadley, Reuben and nine more.")
    first = shown([standard(), teller(), audiobook(), characters(), detail()], estimate)
    its_voices = shown([standard(), teller(open_=True, see=True)], estimate)
    too_slow = shown([standard(fits="This computer only just keeps up with it. There may be a wait now and then."),
                      teller(fits="This computer should keep up with it at normal speed, but only just at 2×."),
                      detail(fits=slow)], estimate)
    coming = shown([standard(), teller(fits="On its way: 24 of 68 MB. It is used as soon as it is here.",
                                       acts=btn("Stop", "stopped"), done=.353), detail()])
    stopped = shown([standard(), teller(fits="24 of 68 MB are here.",
                                        acts=btn("Carry on", "on-its-way") + btn("Remove", "choose")), detail()])
    using = shown([standard(on=False), teller(**in_use), detail()], estimate, **edwin)
    remove = shown([standard(on=False), teller(**in_use), detail()], estimate, over="""
    <div class="veil"><section class="ask" role="dialog" aria-modal="true" aria-labelledby="ask-h">
      <h1 id="ask-h">Remove Storyteller from this computer?</h1>
      <p>That gives back 68 MB. To use it again you would have to download it again. Reading goes on in Standard.</p>
      <div class="ask-end"><button class="btn" data-focus data-go="sets.html?state=in-use">Keep it</button><button class="btn main" data-go="sets.html?state=choose">Remove</button></div>
    </section></div>""", **edwin)

    # From the player: the voices of the set that is in use, and under them the way to the others.
    tellers = "".join(f"""
          <li class="voice">
            <label><input type="radio" name="voice" value="{n}"{" checked" if i == 0 else ""}>
              <span class="voice-play">{icon("play")}</span>
              <span class="voice-name">{n}</span><span class="voice-how">{d}</span>
              <span class="voice-note">{"Reading now" if i == 0 else ""}</span><span class="voice-check">{icon("check")}</span>
            </label>
          </li>""" for i, (n, d) in enumerate(STORYTELLERS[:6]))
    picker = f"""
      <section class="pop pop-voice" role="dialog" aria-labelledby="pop-h">
        <header><h2 id="pop-h">Voice</h2><button class="x" aria-label="Close" data-go="player.html?state=playing">{icon("close")}</button></header>
        <ul class="voices" role="radiogroup" aria-label="Voices">{tellers}
        </ul>
        <footer><button class="btn small" data-go="sets.html?state=in-use">More voices</button><p class="small">Other sets, that read in another way.</p></footer>
      </section>"""
    from_player = desk("page", lib, document(LIGHT, "Pasted text · 6 min", text(P2[1], "schoolteacher")),
                       bar(LIGHT, "Pasted text", 36.1, 60, PARAGRAPHS, "2:10 · 3 min 50 left", voice="Edwin", opened="voice",
                           pop=picker))

    behind_bar = bar(LIGHT, "Pasted text", 60, 60, PARAGRAPHS, "3:36 · 2 min 24 left", mode="catching").replace(
        '<div class="options">', f"""<div class="behind"><p>This computer doesn’t keep up with Standard in full detail.</p>
        <button class="btn small" data-go="sets.html?state=choose">Go back to Standard</button>
        <button class="x" aria-label="Stay with Standard in full detail">{icon("close")}</button></div>
      <div class="options">""")
    behind = desk("page", lib, document(LIGHT, "Pasted text · 6 min", text(P3[0], waiting=True)), behind_bar)

    # The two that need a graphics card: where there is none, the first time, and when the card has gone.
    no_card = shown([standard(), teller(), audiobook(fits=none.format("2.5"), acts="", see=True),
                     characters(fits=none.format("4.5"), acts=""), detail()], estimate)
    ready = "Getting it ready… This first time it can take half a minute. After that it is a few seconds."
    first_time = shown([standard(on=False), teller(), audiobook(fits=runs, acts=btn("Remove"), on=True, here=True, reads=ready, see=True),
                        characters(), detail()], estimate)
    gone_bar = bar(LIGHT, "Pasted text", 60, 80, PARAGRAPHS, "3:36 · 2 min 24 left").replace(
        '<div class="options">', f"""<div class="behind"><p>This computer’s graphics card can’t be found just now, and Characters needs it. Standard reads on.</p>
        <button class="btn small">Try Characters again</button>
        <button class="x" aria-label="Stay with Standard">{icon("close")}</button></div>
      <div class="options">""")
    gone = desk("page", lib, document(LIGHT, "Pasted text · 6 min", text(P3[0], waiting=False)), gone_bar)
    return [("choose", "Only Standard is here", first), ("its-voices", "Hearing a set’s voices", its_voices),
            ("too-slow", "On a slow computer", too_slow), ("on-its-way", "On its way", coming), ("stopped", "Stopped", stopped),
            ("in-use", "Another set is in use", using), ("from-player", "From the player", from_player),
            ("remove", "Remove it", remove), ("behind", "It does not keep up", behind),
            ("no-card", "Without a graphics card", no_card), ("first-time", "The first time on a card", first_time),
            ("card-gone", "The card has gone", gone)]


def words_page():
    """The part of Settings in which a person says how a word is said. Only that part is drawn."""
    lib = library(lighthouse(open_=True) + rest())
    player = bar(title=LIGHT, sub="Pasted text", pos=36.1, ready=60, ticks=PARAGRAPHS, time="2:10 · 3 min 50 left")

    def word(name, said, sounds=False):
        hear = "Stop" if sounds else f"Hear how {name} is said"
        return f"""
          <li><button class="hear" aria-label="{hear}">{BARS if sounds else icon("play")}</button>
            <span class="own-word">{name}</span><span class="own-said">“{said}”</span>
            <button class="btn small" data-go="words.html?state=change">Change</button><button class="btn small">Remove</button></li>"""

    def form(name="", said="", problem="", capital=False, focus="word"):
        def field(label, value, key, under):
            at = " data-focus" if focus == key else ""
            return f"""
          <div><label class="field"><span>{label}</span><input type="text" value="{value}"{at}></label>{under}</div>"""
        note = '<p class="small">With a capital it counts only where it is written with one.</p>' if capital else ""
        how = ('<p class="small">Write it the way it sounds, as you would for a friend: “win”. For a longer one, put hyphens '
               'between its parts and the loud part in capitals: “SUR-sha”.</p>')
        wrong = f'<p class="wrong">{icon("alert")}<span>{problem}</span></p>' if problem else ""
        return f"""
        <div class="own-form">{field("Word or name", name, "word", note)}{field("Said like", said, "said", wrong + how)}
          <div class="own-acts"><button class="btn">{icon("play")}Hear it</button><span class="grow"></span>
            <button class="btn" data-go="words.html?state=list">Cancel</button>
            <button class="btn main" data-go="words.html?state=list">Save</button></div>
        </div>"""

    def shown(body, add=True):
        button = f'<button class="btn" data-go="words.html?state=add">{icon("plus")}Add a word</button>' if add else ""
        page = f"""
    <main class="page" aria-label="Settings">
      <header class="page-head"><span class="grow"></span><button class="btn quiet-btn">{icon("close")}Close</button></header>
      <div class="scroll"><div class="settings-in">
          <h1>Settings</h1>
          <h2>Voice</h2>
          <p class="not-drawn">The voices, as they are now.</p>
          <h2>How words are said</h2>
          <p class="small">When a name or a word is said wrong, write it here the way it sounds.</p>{body}
          {button}
          <h2>Text size</h2>
          <p class="not-drawn">And the rest, as it is now.</p>
        </div></div>
    </main>"""
        return desk("page", lib, page, player)

    def listed(*rows_):
        return f'<ul class="own-words" role="list">{"".join(rows_)}\n        </ul>'

    three = [word("Nguyen", "win"), word("Saoirse", "SUR-sha"), word("SQL", "ess cue ell")]
    return [("empty", "Nothing written yet", shown("")),
            ("add", "Add a word", shown(form("Saoirse", "SUR-sha", capital=True, focus="said"), add=False)),
            ("refused", "Not a way to say it", shown(form("Saoirse", "ˈsɪərʃə", capital=True, focus="said",
             problem="Write how it sounds with the letters a to z, such as “win”."), add=False)),
            ("list", "The list", shown(listed(*three))),
            ("change", "Change one, and hear it", shown(listed(
                word("Nguyen", "win", sounds=True)) + form("Saoirse", "SUR-sha", capital=True)
                + listed(word("SQL", "ess cue ell"))))]


def page_html(title, states):
    templates = "\n".join(f'<template data-state="{k}" data-title="{t}">{body}\n</template>' for k, t, body in states)
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>{title} · Read Aloud (desk)</title>
<link rel="stylesheet" href="style.css">
</head>
<body>
<!-- Written by tools/build.py. Each state is a template; state.js shows the one in ?state=NAME. -->
{ICONS}
{templates}
<script src="state.js"></script>
</body>
</html>
"""


WHAT = {
    "welcome": "The name, one line, one button. The empty frame says what will go where.",
    "voices": "Pressing a voice plays it and picks it. The download runs along the foot.",
    "add": "The same question the Add sheet asks later.",
    "almost-ready": "The player, with the voices still arriving.",
    "no-internet": "What happened, what to check, one button.",
    "library": "One thing playing, another one open on the right.",
    "sheet": "Laid over the page; the library and the player stay in reach.",
    "link": "One field and Add.",
    "reading-in": "The new item at the top and open; the other one plays on.",
    "drop": "The whole window takes the file.",
    "errors": "Each item says what happened, and stays until it is removed.",
    "playing": "The sentence and the word being spoken.",
    "catching-up": "A ring and two words; it carries on by itself.",
    "voice": "The picker of the first run, opened from the bar.",
    "sleep": "Six choices, opened from the bar.",
    "finished": "The end, and the next one in the library.",
    "menu": "Behind the three dots of the row, which are not drawn here.",
    "sheet": "What is made, where, by whom, and how long it takes. One press is enough.",
    "replace": "The same book was saved in another voice before.",
    "saving": "At the foot of the library, whatever is on the page. The other one waits.",
    "stopped": "What is whole stays, and it carries on from there.",
    "saved": "What to do with it now, and the way to it.",
    "no-room": "What happened, what is not lost, and what to do.",
    "choose": "What each is, whether this computer keeps up, and what it costs. Each can be heard first.",
    "its-voices": "Recordings that come with the app: every voice, before anything is downloaded.",
    "too-slow": "Said before anything is downloaded. It can be had all the same.",
    "on-its-way": "It is used as soon as it is here. Nothing waits for it.",
    "in-use": "Its voices are the ones under Voice, above and in the player. It says who reads.",
    "from-player": "The list has the voices of the set that is in use, and the way to the others at its end.",
    "remove": "What it gives back, what it costs, and what reads on.",
    "behind": "A line in the player with the way back, and a cross for whoever would rather wait.",
    "no-card": "What it would take and what there is. No button, and every voice can be heard all the same.",
    "first-time": "It takes long once on every computer, and says so.",
    "card-gone": "The reading goes on by itself. The line says why it sounds otherwise, and leads back.",
    "empty": "Under the voices and their sets: one line, one button.",
    "add": "As one writes it down for a friend. It can be heard before it is kept.",
    "refused": "What to write instead. What was typed stays.",
    "list": "Each with a button to hear it.",
    "change": "The form takes the word's place in the list.",
}


def index(pages):
    groups = ""
    for file, title, states in pages:
        rows_ = "".join(f"""
      <tr><th scope="row"><a href="{file}?state={k}">{t}</a><span>{WHAT[k]}</span></th>
        <td><a href="{file}?state={k}&amp;theme=light" aria-label="{t}, light">Light</a></td>
        <td><a href="{file}?state={k}&amp;theme=dark" aria-label="{t}, dark">Dark</a></td></tr>""" for k, t, _ in states)
        groups += f"\n    <h2>{title}</h2>\n    <table>{rows_}\n    </table>"
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Read Aloud (desk): every state</title>
<link rel="stylesheet" href="style.css">
</head>
<body class="index">
  <main>
    <p class="kicker">{WORDMARK}</p>
    <h1>Desk: everything in one place</h1>
    <p class="lede">The library on the left, the text on the right, the player along the foot. Buttons that lead to another state are linked, so the flows can be clicked through. The name of a state opens it in the system’s theme.</p>{groups}
  </main>
<script src="state.js"></script>
</body>
</html>
"""


def main():
    pages = [("first-run.html", "First run", first_run()), ("add.html", "Library and Add", add_page()),
             ("player.html", "Player", player_page()), ("save.html", "Save as MP3", save_page()),
             ("sets.html", "Sets of voices", sets_page()),
             ("words.html", "How words are said", words_page())]
    for file, title, states in pages:
        (OUT / file).write_text(page_html(title, states), encoding="utf-8")
    (OUT / "index.html").write_text(index(pages), encoding="utf-8")


if __name__ == "__main__":
    main()
