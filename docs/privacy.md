# What stays on the computer, and what goes out

The app says it under Settings, About:

> What you add and what you listen to stays on this computer. Read Aloud reports nothing about you
> or your documents to anybody.
>
> It goes online for three things only: to fetch the voices, once, and other sets of them if you ask for
> one; to fetch a page when you add its link; and, once a day at most, to see whether there is a newer version of Read Aloud, and fetch it.

`src/words.ts` has the same words, and a test holds the two together.

## The three requests

No request has a cookie, an account, or a number that this copy of the app could be known by.
Whoever is asked sees the internet address it comes from, as every web site does.

| When | Whom | What is sent |
| --- | --- | --- |
| **The voices**, when "Get started" is pressed on the first start, and another set of them when "Get it" is pressed under Sets of voices: Storyteller, Audiobook (1.7 GB), Characters (2.7 GB) and Standard in full detail | `huggingface.co`, and the address it sends on to | The names of the files, and `User-Agent: read-aloud/VERSION`. After an interruption also from which byte to go on. |
| **A page**, when somebody adds its link or tries it again | The site the link leads to, and nobody else | The link, `Accept`, and `User-Agent: Mozilla/5.0 (compatible; ReadAloud/VERSION)`. Pictures, scripts and adverts of the page are not fetched. |
| **A newer version**, a few seconds after a start, if nobody has looked for a day, and when somebody presses "Check for updates" | `https://github.com/brann-dev/read-aloud/releases/latest/download/latest.json`, and the address GitHub sends on to. When there is a newer version, its file too, from the same place | `Accept: application/json` (for the file `application/octet-stream`) and `User-Agent: read-aloud`: not the version that runs, not the system, not where the request was sent on from. The answer names the files for every system, and the app picks its own. |

Tauri's updater would call itself `tauri-plugin-updater/2.14.1` there, and say in a `Referer` where
it was sent on from. Both are switched off (`updates::asking`). A test holds the headers against a
server of its own, so that another version of the plugin cannot add one unseen.

When the app cannot replace itself, "Get it" opens the page with the installers in the browser,
which is then the browser's affair.

Audiobook and Characters are spoken on this computer's own graphics card, by a program that comes with the app and
that the app talks to directly: it opens no connection and listens on none. Which card there is, the app only
shows; it tells nobody.

## What else leaves the computer

- **Listening on a phone** is off until it is turned on. The phone then gets the library and the
  sound over the home network, unencrypted ([architecture.md](architecture.md#listening-on-a-phone)).
  Neither goes over the internet.
- **Words that somebody has written down as they sound** (Settings, "How words are said") are in the
  library's file on the computer. No phone is given the list.
- **The Windows installer** fetches Microsoft's WebView2 where Windows lacks it.
- **The web view is the system's.** The app gives it only its own pages, which may connect to
  nothing outside (`Content-Security-Policy`). What Microsoft's or Apple's web view reports to its
  maker by itself was not looked into.
