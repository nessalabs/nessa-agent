# Getting a Mac ready for simulators

## User intent

Saurav, 2026-12-25: "we should probably handle like all the starting the device,
what is present in the user's system, like because we need Xcode downloaded and
all those stuff, so we need to ensure all these are there properly, and then help
users install them if not, with like button presses and so on"
([#2978](https://github.com/nessalabs/nessa-agent/issues/2978)).

[Simulators](simulators.md) already says the first thing a Mac lacks. This
document is how that is found out, and how Nessa installs what a program can
install.

## The pieces

| Piece | What it is |
| --- | --- |
| Lack | The one thing to do next. The list names the first and no other |
| Part | A lack that Nessa can end by itself: iOS, a phone, or serve-sim |
| Install | Nessa getting one part, with how far it is, until it ends or is cancelled |

## Decisions

- **One answer.** What is missing is in `simulators.list` and in the refusal of
  every call that needs it. There is no second call for a setup screen that could
  say something else.
- **It is looked up each time.** Nessa saves nothing about the Mac, so removing
  Xcode or adding iOS by hand shows at the next look.
- **The person's Xcode setting is left alone.** Nessa takes the Xcode that is
  selected if it can run simulators, else one in Applications, and names it only
  to the programs it starts.
- **Files are looked at before a program is run.** `xcrun` on a Mac with no
  developer tools puts up Apple's own window, so it runs only once an Xcode that
  can run simulators was found.
- **Xcode and macOS are the person's to install.** Apple gives no way for an app
  to do it. Its terms are agreed to in Xcode, never by Nessa.
- **Node.js is the person's to install too.** Nessa runs serve-sim with the Node.js on
  the PATH and has none of its own.
- **Making a phone can't be cancelled.** It takes a moment, and `simctl` may finish
  after it was ended. A cancel waits for its end, and the list says what is there then.
- **A cancelled download may read on for a while, and changes nothing.** It loses its
  right to put anything in place at the cancel, and its files go when it ends or at
  the next install.
- **Space is told, not judged.** Apple doesn't say how much iOS needs, and a Mac
  frees space by itself. The answer has what is free, and when the download fails,
  Apple's words.
- **An install is asked for by its part.** So a press on an old screen can't start
  a download that nobody saw a button for.
- **One install at a time, and it ends with Nessa.** How far it is stays in memory.
- **serve-sim comes from npm, in the one version Nessa was built with.** Its size
  and hash are in Nessa, and so are those of `ws`, the one package it loads. It is
  put in Nessa's own folder and never on the Mac's PATH. Rejected: `npm install`,
  which picks what else comes along on the day it runs.
- **An install is a change like the others.** A plugin with `simulators.change` can
  ask for one. Nessa's own tools for an agent do not include it: a download of this
  size is a person's to start.

## Requirements

- **SIMSETUP-001** [test]: The first thing missing is the first of: a Mac, a Mac with Apple silicon, a newer macOS, Xcode, opening Xcode once, iOS, a phone, Node.js, the helper. Apple silicon and macOS are named only when Xcode is missing, since an Xcode that is there works on what it was made for.
  Required scenarios: each-in-order, old-mac-with-xcode, node-missing
- **SIMSETUP-002** [test]: The selected Xcode is used when it can run simulators, else the one in Applications, else its beta. The command line tools alone are not an Xcode. Every program Nessa starts for simulators is told which one, and the Mac's own setting stays. When none is there no program is run.
  Required scenarios: selected-first, tools-only, another-found, none-runs-nothing
- **SIMSETUP-003** [test]: `simulators.install` starts getting the part it names and answers once it has begun. When that part is not missing it does nothing. When something before it is missing it is refused, and says what. While one install runs, asking for its part again joins it and any other part is refused as busy.
  Required scenarios: starts, not-missing, something-before-it, joins, busy
- **SIMSETUP-004** [test]: While an install runs the list says which part and, once it is known, how many percent. After it failed the list says so with the reason, until the next install begins or the part is there. One whose program ended well is looked for during 10 seconds. When it is still not found, or nothing could be looked at, it failed too. When iOS is missing the list says how much space is free.
  Required scenarios: percent, failed-reason, not-found-after, look-fails-after, forgotten-when-there, free-space
- **SIMSETUP-005** [test]: `simulators.cancelInstall` ends the install that runs or begins, and answers once it has ended. One that still waits for the login shell's `PATH` ends without starting Apple's program. What was done before it could be ended stays, and is recorded as installed. Nothing half made is used. With none running it does nothing.
  Required scenarios: ends-the-program, while-it-begins, done-before, nothing-running
- **SIMSETUP-006** [test]: serve-sim is used only when what was downloaded has the size and hash Nessa was built with. It is put in place whole or not at all, and only in the folder Nessa made for it.
  Required scenarios: whole, wrong-hash, no-network, cut-short, cancelled, own-copy-left-alone
- **SIMSETUP-007** [test]: A phone is made of the newest iPhone the newest iOS on the Mac can run.
  Required scenarios: newest-phone, newest-system
- **SIMSETUP-008** [test]: An install is recorded twice under its request id, who asked ahead of doing it and then how it ended, also when it was cancelled. One whose first record can't be written is not begun. When the second can't be written the list says so and tries again each time, until it is written, and a cancel is answered as perhaps done.
  Required scenarios: recorded, cancelled-recorded, record-fails, second-record-fails

## Not here

- Erasing a phone that doesn't start, and serve-sim's repair of lost touches.
- The screens. They come with the simulator's own.

## Not tried on a Mac

- How `xcodebuild -downloadPlatform iOS` writes its progress was read in what people
  posted, not seen. When no percent is found the list has none.
- Whether Apple's download goes on by itself after its command was ended.
- `xcodebuild -checkFirstLaunchStatus` is taken to tell that Xcode was never opened.
  Apple documents it for first launch tasks, and nothing for its terms.
- Whether a signed Nessa may load serve-sim's native part.
- macOS 26.6 is what Xcode 27 needs, the version the App Store has on 2026-12-27. It
  is one constant in `nessa-simulators-apple`, and changes when Apple's does.
