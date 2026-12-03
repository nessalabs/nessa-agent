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
\* still on that address; anything else is stale and dropped.
\*
\* One browser tab a is modelled beside the lead, with two addresses 0 and 1.
\* Requests are numbered 1..MaxAsk.
EXTENDS Naturals, FiniteSets

MaxAsk == 2
Addr == {0, 1}

VARIABLES front, open, url, known, audible, card, warm, asked, flights, shot, shotAsk, freshOk
vars == <<front, open, url, known, audible, card, warm, asked, flights, shot, shotAsk, freshOk>>

None == 9

Flights == [ask : 1..MaxAsk, addr : Addr]

TypeOK ==
  /\ front \in {"lead", "a"}
  /\ open \in BOOLEAN
  /\ url \in Addr /\ known \in Addr
  /\ audible \in BOOLEAN
  /\ card \in {"idle", "wait", "shown"}
  /\ warm \in BOOLEAN
  /\ asked \in 0..MaxAsk
  /\ flights \subseteq Flights
  /\ shot \in {None} \cup Addr
  /\ shotAsk \in 0..MaxAsk
  /\ freshOk \in BOOLEAN

Init ==
  /\ front = "a" /\ open = TRUE /\ url = 0 /\ known = 0 /\ audible = FALSE
  /\ card = "idle" /\ warm = FALSE
  /\ asked = 0 /\ flights = {} /\ shot = None /\ shotAsk = 0
  /\ freshOk = TRUE

\* The pointer comes to rest on the tab. A card was shown a moment ago, so
\* this one opens at once; otherwise it waits out the delay.
Enter ==
  /\ open /\ front # "a" /\ card = "idle"
  /\ card' = IF warm THEN "shown" ELSE "wait"
  /\ UNCHANGED <<front, open, url, known, audible, warm, asked, flights, shot, shotAsk, freshOk>>

Elapse ==
  /\ card = "wait"
  /\ card' = "shown" /\ warm' = TRUE
  /\ UNCHANGED <<front, open, url, known, audible, asked, flights, shot, shotAsk, freshOk>>

Leave ==
  /\ card # "idle"
  /\ card' = "idle"
  /\ UNCHANGED <<front, open, url, known, audible, warm, asked, flights, shot, shotAsk, freshOk>>

Cool ==
  /\ card = "idle" /\ warm
  /\ warm' = FALSE
  /\ UNCHANGED <<front, open, url, known, audible, card, asked, flights, shot, shotAsk, freshOk>>

\* Selecting a tab closes any card. The tab leaving the front asks for its
\* picture before its page is hidden.
ToLead ==
  /\ front = "a"
  /\ front' = "lead" /\ card' = "idle"
  /\ IF open /\ asked < MaxAsk
       THEN /\ asked' = asked + 1
            /\ flights' = flights \cup {[ask |-> asked + 1, addr |-> known]}
       ELSE UNCHANGED <<asked, flights>>
  /\ UNCHANGED <<open, url, known, audible, warm, shot, shotAsk, freshOk>>

ToTab ==
  /\ front = "lead" /\ open
  /\ front' = "a" /\ card' = "idle"
  /\ UNCHANGED <<open, url, known, audible, warm, asked, flights, shot, shotAsk, freshOk>>

\* The page moves by itself (a link, a redirect, a script), front or not.
Navigate ==
  /\ open
  /\ url' = 1 - url
  /\ UNCHANGED <<front, open, known, audible, card, warm, asked, flights, shot, shotAsk, freshOk>>

\* A read reports the page's address and whether it is audible. A new address
\* forgets the picture of the old one.
Read ==
  /\ open
  /\ known' = url
  /\ audible' \in BOOLEAN
  /\ shot' = IF url # known THEN None ELSE shot
  /\ shotAsk' = IF url # known THEN 0 ELSE shotAsk
  /\ UNCHANGED <<front, open, url, card, warm, asked, flights, freshOk>>

Reply(f) ==
  /\ f \in flights
  /\ flights' = flights \ {f}
  /\ IF open /\ f.ask = asked /\ f.addr = known
       THEN shot' = f.addr /\ shotAsk' = f.ask /\ freshOk' = (f.ask = asked)
       ELSE UNCHANGED <<shot, shotAsk, freshOk>>
  /\ UNCHANGED <<front, open, url, known, audible, card, warm, asked>>

Close ==
  /\ open
  /\ open' = FALSE /\ front' = "lead" /\ card' = "idle"
  /\ audible' = FALSE /\ shot' = None /\ shotAsk' = 0
  /\ UNCHANGED <<url, known, warm, asked, flights, freshOk>>

Next ==
  \/ Enter \/ Elapse \/ Leave \/ Cool \/ ToLead \/ ToTab \/ Navigate \/ Read \/ Close
  \/ \E f \in flights : Reply(f)

Spec == Init /\ [][Next]_vars

\* A card is only ever shown for an open tab behind the front one.
CardBehindFront == card # "idle" => open /\ front # "a"
\* A closed tab keeps no picture and no speaker.
ClosedForgotten == ~open => shot = None /\ ~audible
\* The picture is of the address the tab's card names.
PictureIsThePage == shot # None => shot = known
\* A picture is kept only from the reply to the latest request: an older,
\* slower reply never replaces a newer picture.
LatestPicture == freshOk /\ shotAsk <= asked
====
