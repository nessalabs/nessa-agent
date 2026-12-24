---- MODULE BrowserWindowCredential ----
\* What a browser signed in with a login link holds. The browser is the
\* person's window: it acts as the principal the desktop window lists chats
\* as (the catalogue owner: the panel surface when one is provisioned,
\* otherwise the owner), with that principal's grants. Those grants open
\* terminals as the operator's OS user, so a window is the operator, and no
\* rule here pretends to limit what a window may do. What the model keeps
\* exact is when a window credential exists: a claim adds one, only from a
\* code whose minter is still live when the code is claimed, never ending
\* the operator's own credentials; and both of the operator's offline paths,
\* provisioning the panel and recovering the owner, end every window.
EXTENDS Naturals, Sequences
CONSTANTS MaxWindows

\* The guards the negative controls weaken.
ClaimChecksMinter == TRUE
WindowRotates == FALSE
WindowPrincipal(catalogue) == catalogue
OfflineEndsWindows == TRUE

\* panel: whether the panel surface is provisioned. ownerGen/panelGen: which
\* issue of the owner's and the panel's own credential is live. code: the
\* waiting code's minter (a kind and a reference), or none. windows: each
\* window credential's principal, the generations it was issued under and
\* whether it is live. Ghosts: fromEnded (its minter had ended before its claim),
\* operatorLost (a claim ended the owner's or the panel's credential),
\* offline (how many offline issues happened, to bound the run).
VARIABLES panel, ownerGen, panelGen, ownerLive, panelLive, code, windows, offline
vars == <<panel, ownerGen, panelGen, ownerLive, panelLive, code, windows, offline>>

None == [kind |-> "none", ref |-> 0, gen |-> 0, ended |-> FALSE]

Catalogue == IF panel THEN "panel" ELSE "owner"

MinterLive(c) ==
  CASE c.kind = "owner" -> c.gen = ownerGen /\ ownerLive
    [] c.kind = "panel" -> panel /\ c.gen = panelGen /\ panelLive
    [] c.kind = "window" -> c.ref \in 1..Len(windows) /\ windows[c.ref].live
    [] OTHER -> FALSE

Sources ==
  {[kind |-> "owner", ref |-> 0, gen |-> ownerGen, ended |-> FALSE]}
  \cup (IF panel THEN {[kind |-> "panel", ref |-> 0, gen |-> panelGen, ended |-> FALSE]} ELSE {})
  \cup {[kind |-> "window", ref |-> i, gen |-> 0, ended |-> FALSE] : i \in 1..Len(windows)}

\* Ghost: the actions that end a credential mark the waiting code when they
\* end its minter, independently of the claim's own check.
EndsMinter(c, kinds, ref) ==
  IF c # None /\ c.kind \in kinds /\ (c.kind # "window" \/ ref = 0 \/ c.ref = ref)
  THEN [c EXCEPT !.ended = TRUE] ELSE c

Init == /\ panel \in BOOLEAN
        /\ ownerGen = 0 /\ panelGen = 0 /\ ownerLive = TRUE /\ panelLive = TRUE
        /\ code = None /\ windows = <<>> /\ offline = 0

\* A session holding organization.manage asks for a code: the owner, the
\* panel, or a window. A product-issued administrator cannot hold it.
Mint(c) ==
  /\ code = None /\ Len(windows) < MaxWindows
  /\ MinterLive(c)
  /\ code' = c
  /\ UNCHANGED <<panel, ownerGen, panelGen, ownerLive, panelLive, windows, offline>>

Claim ==
  /\ code # None
  /\ (ClaimChecksMinter => MinterLive(code))
  /\ windows' = Append(windows,
        [principal |-> WindowPrincipal(Catalogue), ownerGen |-> ownerGen,
         panelGen |-> panelGen, live |-> TRUE, fromEnded |-> code.ended])
  /\ IF WindowRotates
     THEN IF Catalogue = "panel" THEN panelLive' = FALSE /\ UNCHANGED ownerLive
          ELSE ownerLive' = FALSE /\ UNCHANGED panelLive
     ELSE UNCHANGED <<ownerLive, panelLive>>
  /\ code' = None
  /\ UNCHANGED <<panel, ownerGen, panelGen, offline>>

\* The claim is refused when its minter has ended; the code is spent.
Refuse ==
  /\ code # None /\ ~MinterLive(code) /\ ClaimChecksMinter
  /\ code' = None
  /\ UNCHANGED <<panel, ownerGen, panelGen, ownerLive, panelLive, windows, offline>>

EndWindows(ws) ==
  IF OfflineEndsWindows
  THEN [i \in 1..Len(ws) |-> [ws[i] EXCEPT !.live = FALSE]]
  ELSE ws

\* The desktop app finds its token file missing (or a host gets its first
\* desktop app) and the local operator provisions the panel.
Provision ==
  /\ offline < 2
  /\ panel' = TRUE
  /\ panelGen' = IF panel THEN panelGen + 1 ELSE panelGen
  /\ panelLive' = TRUE
  /\ windows' = EndWindows(windows)
  /\ offline' = offline + 1
  /\ code' = EndsMinter(code, IF panel THEN {"panel", "window"} ELSE {"window"}, 0)
  /\ UNCHANGED <<ownerGen, ownerLive>>

\* The local operator replaces the owner credential from the owner token.
Recover ==
  /\ offline < 2
  /\ ownerGen' = ownerGen + 1 /\ ownerLive' = TRUE
  /\ windows' = EndWindows(windows)
  /\ offline' = offline + 1
  /\ code' = EndsMinter(code, {"owner", "window"}, 0)
  /\ UNCHANGED <<panel, panelGen, panelLive>>

Revoke(i) ==
  /\ i \in 1..Len(windows) /\ windows[i].live
  /\ windows' = [windows EXCEPT ![i].live = FALSE]
  /\ code' = EndsMinter(code, {"window"}, i)
  /\ UNCHANGED <<panel, ownerGen, panelGen, ownerLive, panelLive, offline>>

Next == \/ \E c \in Sources: Mint(c)
        \/ Claim
        \/ Refuse
        \/ Provision
        \/ Recover
        \/ \E i \in 1..MaxWindows: Revoke(i)

Spec == Init /\ [][Next]_vars

TypeOK == /\ panel \in BOOLEAN /\ ownerGen \in 0..2 /\ panelGen \in 0..2
          /\ Len(windows) <= MaxWindows /\ offline \in 0..2

\* Every window came from a code whose minter was still live when claimed.
ClaimNeedsLiveMinter == \A i \in 1..Len(windows): ~windows[i].fromEnded

\* A claim never ends the owner's or the panel's own credential.
WindowNeverEndsOperator == ownerLive /\ panelLive

\* A live window lists the same chats as the desktop window.
SameChatsAsDesktop ==
  \A i \in 1..Len(windows): windows[i].live => windows[i].principal = Catalogue

\* Provisioning the panel or recovering the owner ends every window issued
\* before it.
OfflineIssueEndsWindows ==
  \A i \in 1..Len(windows):
    windows[i].live => windows[i].ownerGen = ownerGen /\ windows[i].panelGen = panelGen

====
