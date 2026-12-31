---------------- MODULE PanelPageWatch ----------------
EXTENDS Naturals
CONSTANTS Limit, MaxWindow, MaxMount, MaxText
VARIABLES window, open, page, mount, stuck, text, before,
          watch, missed, held, stopped, sent, owed, handed, floor
copying == <<owed, handed, floor>>
vars == <<window, open, page, mount, stuck, text, before,
          watch, missed, held, stopped, sent, copying>>

Unwatched == [window |-> 0, mount |-> 0]
Here(m) == [window |-> window, mount |-> m]
Says(kind, n, t) == [kind |-> kind, window |-> window, n |-> n, text |-> t]

Init ==
  /\ window = 1 /\ open = TRUE
  /\ page = "none" /\ mount = 0 /\ stuck = FALSE
  /\ text = 0 /\ before = 0
  /\ watch = Unwatched /\ missed = 0 /\ held = 0 /\ stopped = FALSE
  /\ sent = {} /\ owed = 0 /\ handed = FALSE /\ floor = 0

Type ==
  /\ open /\ ~stuck /\ text < MaxText
  /\ text' = text + 1
  /\ sent' = IF page # "none"
             THEN sent \cup {Says("text", 0, text + 1)} ELSE sent
  /\ UNCHANGED <<window, open, page, mount, stuck, before,
                 watch, missed, held, stopped, copying>>

AskToDraw ==
  /\ open /\ ~stuck /\ page = "none" /\ owed = 0 /\ ~stopped /\ mount + window <= MaxMount
  /\ mount' = mount + 1 /\ page' = "asked" /\ before' = text
  /\ sent' = sent \cup {Says("draw", mount + 1, text)}
  /\ UNCHANGED <<window, open, stuck, text, watch, missed, held,
                 stopped, copying>>

Larger(a, b) == IF a > b THEN a ELSE b
Newest(m) == IF handed THEN m.text ELSE Larger(m.text, held)

HearDraw(m) ==
  /\ m \in sent /\ m.kind = "draw"
  /\ sent' = sent \ {m}
  /\ IF m.window = window /\ open
     THEN /\ watch' = Here(m.n) /\ missed' = 0
          /\ held' = Newest(m) /\ handed' = FALSE
     ELSE UNCHANGED <<watch, missed, held, handed>>
  /\ UNCHANGED <<window, open, page, mount, stuck, text, before,
                 stopped, owed, floor>>

Draw ==
  /\ open /\ ~stuck /\ page = "asked" /\ watch = Here(mount)
  /\ page' = "live"
  /\ UNCHANGED <<window, open, mount, stuck, text, before,
                 watch, missed, held, stopped, sent, copying>>

TakeDown ==
  /\ open /\ ~stuck /\ page = "live"
  /\ page' = "none" /\ before' = 0
  /\ sent' = sent \cup {Says("gone", mount, text)}
  /\ UNCHANGED <<window, open, mount, stuck, text,
                 watch, missed, held, stopped, copying>>

HearGone(m) ==
  /\ m \in sent /\ m.kind = "gone"
  /\ sent' = sent \ {m}
  /\ IF watch = [window |-> m.window, mount |-> m.n]
     THEN /\ watch' = Unwatched /\ missed' = 0
          /\ held' = 0 /\ floor' = m.text
     ELSE UNCHANGED <<watch, missed, held, floor>>
  /\ UNCHANGED <<window, open, page, mount, stuck, text, before,
                 stopped, owed, handed>>

HearText(m) ==
  /\ m \in sent /\ m.kind = "text"
  /\ sent' = sent \ {m}
  /\ IF m.window = window /\ open /\ m.text > floor
     THEN held' = Newest(m) /\ handed' = FALSE
     ELSE UNCHANGED <<held, handed>>
  /\ UNCHANGED <<window, open, page, mount, stuck, text, before,
                 watch, missed, stopped, owed, floor>>

Hang ==
  /\ open /\ page = "live" /\ ~stuck
  /\ stuck' = TRUE
  /\ UNCHANGED <<window, open, page, mount, text, before, watch,
                 missed, held, stopped, sent, copying>>

Finish ==
  /\ open /\ stuck
  /\ stuck' = FALSE
  /\ UNCHANGED <<window, open, page, mount, text, before, watch,
                 missed, held, stopped, sent, copying>>

NoAnswer ==
  /\ open /\ watch # Unwatched /\ missed < Limit
  /\ missed' = missed + 1
  /\ UNCHANGED <<window, open, page, mount, stuck, text, before,
                 watch, held, stopped, sent, copying>>

Answer ==
  /\ open /\ ~stuck /\ watch # Unwatched /\ missed > 0
  /\ missed' = 0
  /\ UNCHANGED <<window, open, page, mount, stuck, text, before,
                 watch, held, stopped, sent, copying>>

Replace ==
  /\ open /\ watch # Unwatched /\ missed = Limit /\ window < MaxWindow
  /\ open' = FALSE /\ stopped' = TRUE
  /\ stuck' = FALSE /\ before' = 0 /\ page' = "none"
  /\ watch' = Unwatched /\ missed' = 0
  /\ UNCHANGED <<window, mount, text, held, sent, copying>>

NewWindow ==
  /\ window' = window + 1 /\ open' = TRUE /\ mount' = 0
  /\ text' = 0 /\ owed' = held /\ handed' = (held > 0) /\ floor' = 0
  /\ page' = "none" /\ stuck' = FALSE /\ before' = 0
  /\ watch' = Unwatched /\ missed' = 0
  /\ UNCHANGED <<held, sent>>

Reopen == ~open /\ NewWindow /\ UNCHANGED stopped

LoadAgain ==
  /\ open /\ window < MaxWindow /\ NewWindow
  /\ stopped' = (stopped \/ watch # Unwatched)

PutBack ==
  /\ open /\ owed > 0
  /\ text' = Larger(text, owed) /\ owed' = 0
  /\ sent' = sent \cup {Says("back", 0, 0)}
  /\ UNCHANGED <<window, open, page, mount, stuck, before, watch,
                 missed, held, stopped, handed, floor>>

HearBack(m) ==
  /\ m \in sent /\ m.kind = "back"
  /\ sent' = sent \ {m}
  /\ IF m.window = window /\ open /\ handed
     THEN held' = 0 /\ handed' = FALSE
     ELSE UNCHANGED <<held, handed>>
  /\ UNCHANGED <<window, open, page, mount, stuck, text, before,
                 watch, missed, stopped, owed, floor>>

TryAgain ==
  /\ open /\ ~stuck /\ stopped
  /\ stopped' = FALSE
  /\ UNCHANGED <<window, open, page, mount, stuck, text, before,
                 watch, missed, held, sent, copying>>

Next ==
  \/ Type \/ AskToDraw \/ Draw \/ TakeDown \/ Hang \/ Finish \/ NoAnswer
  \/ Answer \/ Replace \/ Reopen \/ LoadAgain
  \/ PutBack \/ TryAgain
  \/ \E m \in sent : HearDraw(m) \/ HearGone(m) \/ HearText(m)
                     \/ HearBack(m)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ window \in 1..MaxWindow /\ mount \in 0..MaxMount
  /\ page \in {"none", "asked", "live"}
  /\ missed \in 0..Limit
  /\ text \in 0..MaxText /\ before \in 0..MaxText /\ held \in 0..MaxText

NoPageHangsUnwatched == page = "live" => watch = Here(mount)
AStoppedPageWaits == stopped => page = "none"
WordsAreSafeBeforeThePage == page = "live" => held >= before
WordsTheHostHasComeBack == (open /\ owed = 0) => text >= held
WordsNotPutBackAreStillHeld == owed > 0 => held >= owed
NoOldWordsAreHeld ==
  (sent = {} /\ open /\ page = "none" /\ owed = 0) => held = 0
NothingIsWatchedForNothing ==
  (sent = {} /\ open /\ page = "none") => watch = Unwatched
=======================================================
