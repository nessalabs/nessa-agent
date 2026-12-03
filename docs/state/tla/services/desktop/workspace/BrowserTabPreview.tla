---- MODULE BrowserTabPreview ----
\* A browser tab in a project's tab row shows a card when the pointer rests on
\* it: the page's title and host and a picture of the page, plus a speaker on
\* the tab while its page plays sound. The front tab shows no card: its page
\* is on screen already.
\*
\* The native page is the only authority on its address and its sound. The
\* window learns both from reads (known, audible). A picture is taken when a
\* tab leaves the front, the moment before its page is hidden, and is stamped
\* with the request's number and the address the window knew. A reply is kept
\* only if it answers the latest request for a tab that is still open and
\* still on that document; anything else is stale and dropped. A page can
\* leave an address and come back to it (A, B, A), so the window counts the
\* moves it has read (seen) and a picture is stamped with that count, not
\* only with the address.
\*
\* One browser tab a is modelled beside the lead, with two addresses 0 and 1.
\* Requests are numbered 1..MaxAsk; the page moves at most MaxMove times.
EXTENDS Naturals, FiniteSets

MaxAsk == 2
MaxMove == 2
Addr == {0, 1}

VARIABLES front, open, url, moves, known, seen, audible, card, warm, asked, flights, shot, shotSeen, shotAsk, freshOk
vars == <<front, open, url, moves, known, seen, audible, card, warm, asked, flights, shot, shotSeen, shotAsk, freshOk>>

None == 9

Flights == [ask : 1..MaxAsk, addr : Addr, seen : 0..MaxMove]

TypeOK ==
  /\ front \in {"lead", "a"}
  /\ open \in BOOLEAN
  /\ url \in Addr /\ known \in Addr
  /\ moves \in 0..MaxMove /\ seen \in 0..MaxMove
  /\ audible \in BOOLEAN
  /\ card \in {"idle", "wait", "shown"}
  /\ warm \in BOOLEAN
  /\ asked \in 0..MaxAsk
  /\ flights \subseteq Flights
  /\ shot \in {None} \cup Addr
  /\ shotSeen \in 0..MaxMove
  /\ shotAsk \in 0..MaxAsk
  /\ freshOk \in BOOLEAN

Init ==
  /\ front = "a" /\ open = TRUE /\ url = 0 /\ known = 0 /\ audible = FALSE
  /\ moves = 0 /\ seen = 0 /\ shotSeen = 0
  /\ card = "idle" /\ warm = FALSE
  /\ asked = 0 /\ flights = {} /\ shot = None /\ shotAsk = 0
  /\ freshOk = TRUE

\* The pointer comes to rest on the tab. A card was shown a moment ago, so
\* this one opens at once; otherwise it waits out the delay.
Enter ==
  /\ open /\ front # "a" /\ card = "idle"
  /\ card' = IF warm THEN "shown" ELSE "wait"
  /\ UNCHANGED <<front, open, url, moves, known, seen, audible, warm, asked, flights, shot, shotSeen, shotAsk, freshOk>>

Elapse ==
  /\ card = "wait"
  /\ card' = "shown" /\ warm' = TRUE
  /\ UNCHANGED <<front, open, url, moves, known, seen, audible, asked, flights, shot, shotSeen, shotAsk, freshOk>>

Leave ==
  /\ card # "idle"
  /\ card' = "idle"
  /\ UNCHANGED <<front, open, url, moves, known, seen, audible, warm, asked, flights, shot, shotSeen, shotAsk, freshOk>>

Cool ==
  /\ card = "idle" /\ warm
  /\ warm' = FALSE
  /\ UNCHANGED <<front, open, url, moves, known, seen, audible, card, asked, flights, shot, shotSeen, shotAsk, freshOk>>

\* Selecting a tab closes any card. The tab leaving the front asks for its
\* picture before its page is hidden.
ToLead ==
  /\ front = "a"
  /\ front' = "lead" /\ card' = "idle"
  /\ IF open /\ asked < MaxAsk
       THEN /\ asked' = asked + 1
            /\ flights' = flights \cup {[ask |-> asked + 1, addr |-> known, seen |-> seen]}
       ELSE UNCHANGED <<asked, flights>>
  /\ UNCHANGED <<open, url, moves, known, seen, audible, warm, shot, shotSeen, shotAsk, freshOk>>

ToTab ==
  /\ front = "lead" /\ open
  /\ front' = "a" /\ card' = "idle"
  /\ UNCHANGED <<open, url, moves, known, seen, audible, warm, asked, flights, shot, shotSeen, shotAsk, freshOk>>

\* The page moves by itself (a link, a redirect, a script), front or not.
Navigate ==
  /\ open /\ moves < MaxMove
  /\ url' = 1 - url /\ moves' = moves + 1
  /\ UNCHANGED <<front, open, known, seen, audible, card, warm, asked, flights, shot, shotSeen, shotAsk, freshOk>>

\* A read reports the page's address and whether it is audible. A read that
\* finds the page moved counts the move and forgets the old picture. A read
\* can miss moves that went there and back (A, B, A): the next one it sees
\* still counts as one, which is all the stamp needs.
Read ==
  /\ open
  /\ known' = url
  /\ audible' \in BOOLEAN
  /\ IF url # known
       THEN /\ seen' = moves /\ shot' = None /\ shotAsk' = 0
       ELSE UNCHANGED <<seen, shot, shotAsk>>
  /\ UNCHANGED <<front, open, url, moves, card, warm, asked, flights, shotSeen, freshOk>>

Reply(f) ==
  /\ f \in flights
  /\ flights' = flights \ {f}
  /\ IF open /\ f.ask = asked /\ f.seen = seen /\ f.addr = known
       THEN /\ shot' = f.addr /\ shotSeen' = f.seen /\ shotAsk' = f.ask
            /\ freshOk' = (f.ask = asked)
       ELSE UNCHANGED <<shot, shotSeen, shotAsk, freshOk>>
  /\ UNCHANGED <<front, open, url, moves, known, seen, audible, card, warm, asked>>

Close ==
  /\ open
  /\ open' = FALSE /\ front' = "lead" /\ card' = "idle"
  /\ audible' = FALSE /\ shot' = None /\ shotAsk' = 0
  /\ UNCHANGED <<url, moves, known, seen, warm, asked, flights, shotSeen, freshOk>>

Next ==
  \/ Enter \/ Elapse \/ Leave \/ Cool \/ ToLead \/ ToTab \/ Navigate \/ Read \/ Close
  \/ \E f \in flights : Reply(f)

Spec == Init /\ [][Next]_vars

\* A card is only ever shown for an open tab behind the front one.
CardBehindFront == card # "idle" => open /\ front # "a"
\* A closed tab keeps no picture and no speaker.
ClosedForgotten == ~open => shot = None /\ ~audible
\* The picture is of the page the tab's card names: its address, and no
\* earlier visit to that address.
PictureIsThePage == shot # None => shot = known /\ shotSeen = seen
\* A picture is kept only from the reply to the latest request: an older,
\* slower reply never replaces a newer picture.
LatestPicture == freshOk /\ shotAsk <= asked
====
