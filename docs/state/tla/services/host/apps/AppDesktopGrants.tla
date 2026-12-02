---- MODULE AppDesktopGrants ----
\* One installed app's notifications and tray item on this computer.
\*
\* Nessa writes the app's grants file; the app's own host process reads it
\* and is the one owner of what the app has up: its notices and its tray
\* item. Every post, tray change, grant apply and click runs under the host's
\* one lock, so a revoke applied after a post finds that post and takes it
\* back. A click the system delivers late is checked against what is up now.
\*
\* The system may refuse to take a notice back. One it refuses stays the
\* host's (`owned` but not `live`): it counts toward the limit, hears no
\* click, and is tried again until the system lets it go.
EXTENDS FiniteSets, Naturals

CONSTANTS Tags, MaxShown

Kinds == {"notifications", "tray"}
Hosts == {"none", "running", "stopped", "crashed"}

VARIABLES
  written,     \* the grants file, as Nessa last wrote it
  applied,     \* the grants the running host acts on
  owned,       \* the notices the host posted and the system has not let go
  live,        \* of those, the ones posted under a grant that still holds
  up,          \* the notices the system shows
  tray,        \* the host's tray item is up
  trayClick,   \* a tray pick in flight: on the menu up now, or an older one
  host,        \* the app's process
  placed,      \* its launcher exists
  clicks,      \* notice clicks the system has not delivered yet
  misroute,    \* a click reached the page for something not up and granted
  keptOnQuit   \* the system refused to take a notice back as the host quit

vars == <<written, applied, owned, live, up, tray, trayClick, host, placed,
          clicks, misroute, keptOnQuit>>

TypeOK ==
  /\ written \subseteq Kinds /\ applied \subseteq Kinds
  /\ owned \subseteq Tags /\ live \subseteq owned /\ up \subseteq Tags
  /\ tray \in BOOLEAN /\ trayClick \in {"none", "current", "old"}
  /\ host \in Hosts /\ placed \in BOOLEAN
  /\ clicks \subseteq Tags
  /\ misroute \in BOOLEAN /\ keptOnQuit \in BOOLEAN

Init ==
  /\ written = {} /\ applied = {}
  /\ owned = {} /\ live = {} /\ up = {}
  /\ tray = FALSE /\ trayClick = "none"
  /\ host = "none" /\ placed = FALSE
  /\ clicks = {}
  /\ misroute = FALSE /\ keptOnQuit = FALSE

Running == host = "running"

\* A tray pick made on a menu that is no longer up.
Stale == IF trayClick = "current" THEN "old" ELSE trayClick

\* ---- Nessa ----

\* Install after the person's Install, which named what the app asks for.
Install ==
  /\ ~placed
  /\ placed' = TRUE
  /\ written' = Kinds
  /\ UNCHANGED <<applied, owned, live, up, tray, trayClick, host, clicks,
                 misroute, keptOnQuit>>

\* Settings turns one on or off. The file is written whole.
Grant(k) ==
  /\ placed /\ k \notin written
  /\ written' = written \cup {k}
  /\ UNCHANGED <<applied, owned, live, up, tray, trayClick, host, placed,
                 clicks, misroute, keptOnQuit>>

Revoke(k) ==
  /\ placed /\ k \in written
  /\ written' = written \ {k}
  /\ UNCHANGED <<applied, owned, live, up, tray, trayClick, host, placed,
                 clicks, misroute, keptOnQuit>>

\* Uninstall removes the launcher only once the app is not running.
Remove ==
  /\ placed /\ host \in {"none", "stopped", "crashed"}
  /\ placed' = FALSE /\ written' = {}
  /\ UNCHANGED <<applied, owned, live, up, tray, trayClick, host, clicks,
                 misroute, keptOnQuit>>

\* ---- The app's host ----

\* A start takes back whatever an earlier run of this app left up.
Start ==
  /\ placed /\ host \in {"none", "stopped", "crashed"}
  /\ host' = "running"
  /\ applied' = written
  /\ up' = {} /\ owned' = {} /\ live' = {} /\ tray' = FALSE
  /\ clicks' = {} /\ trayClick' = "none" /\ keptOnQuit' = FALSE
  /\ UNCHANGED <<written, placed, misroute>>

\* The watch reads the file. Each read first tries again the notices the
\* system would not let go; it lets go of any of them (`gone`) or none.
\* When the file takes notifications away, every live notice is asked back,
\* and the ones the system keeps stay owned, no longer live.
Apply ==
  /\ Running /\ applied # written
  /\ applied' = written
  /\ IF "notifications" \in written
       THEN \E gone \in SUBSET (owned \ live) :
              /\ owned' = owned \ gone /\ up' = up \ gone
              /\ UNCHANGED live
       ELSE \E gone \in SUBSET owned :
              /\ owned' = owned \ gone /\ up' = up \ gone
              /\ live' = {}
  /\ tray' = (tray /\ "tray" \in written)
  /\ trayClick' = IF "tray" \in written THEN trayClick ELSE Stale
  /\ UNCHANGED <<written, host, placed, clicks,
                 misroute, keptOnQuit>>

\* A read that finds the file unchanged still tries the stragglers again.
Retry(t) ==
  /\ Running /\ t \in owned \ live
  /\ owned' = owned \ {t} /\ up' = up \ {t}
  /\ UNCHANGED <<written, applied, live, tray, trayClick, host, placed,
                 clicks, misroute, keptOnQuit>>

PostAllowed(t) == "notifications" \in applied

\* The system takes a post (`o`, `l`, `u`: what is owned, live and up once
\* room is made), or does not say. One it does not confirm may show anyway
\* (the case drawn here, since one that does not show asks nothing more):
\* it stays the host's, not live, until the system lets it go.
Posted(t, o, l, u) ==
  /\ owned' = o \cup {t} /\ up' = u \cup {t}
  /\ live' \in {l \cup {t}, l \ {t}}

\* The page asks for a notice. Refused unless granted. A full list makes
\* room first by taking back the oldest; if the system keeps it, nothing is
\* posted. Posted again under its tag, a straggler is live again.
Post(t) ==
  /\ Running /\ PostAllowed(t)
  /\ IF t \in owned \/ Cardinality(owned) < MaxShown
     THEN Posted(t, owned, live, up)
     ELSE \E e \in owned : Posted(t, owned \ {e}, live \ {e}, up \ {e})
  /\ UNCHANGED <<written, applied, tray, trayClick, host, placed, clicks,
                 misroute, keptOnQuit>>

\* Taken back by the page. A refusal changes nothing and is said.
Withdraw(t) ==
  /\ Running /\ t \in owned
  /\ owned' = owned \ {t} /\ live' = live \ {t} /\ up' = up \ {t}
  /\ UNCHANGED <<written, applied, tray, trayClick, host, placed,
                 clicks, misroute, keptOnQuit>>

SetTray ==
  /\ Running /\ "tray" \in applied
  /\ tray' = TRUE /\ trayClick' = Stale
  /\ UNCHANGED <<written, applied, owned, live, up, host, placed, clicks,
                 misroute, keptOnQuit>>

ClearTray ==
  /\ Running /\ tray
  /\ tray' = FALSE /\ trayClick' = Stale
  /\ UNCHANGED <<written, applied, owned, live, up, host, placed,
                 clicks, misroute, keptOnQuit>>

\* The person clicks; the system hands it over later, on its own thread.
\* One click is in flight at a time: a second adds nothing a first does not.
ClickNotice(t) ==
  /\ t \in up /\ clicks = {}
  /\ clicks' = clicks \cup {t}
  /\ UNCHANGED <<written, applied, owned, live, up, tray, trayClick, host,
                 placed, misroute, keptOnQuit>>

ClickTray ==
  /\ Running /\ tray /\ trayClick = "none"
  /\ trayClick' = "current"
  /\ UNCHANGED <<written, applied, owned, live, up, tray, host,
                 placed, clicks, misroute, keptOnQuit>>

\* What the host checks before it hands a click to the page.
NoticeLive(t) == t \in live /\ "notifications" \in applied
TrayLive == tray /\ trayClick = "current" /\ "tray" \in applied

\* A click reaches the page only for a notice on screen and granted now.
DeliverNotice(t) ==
  /\ Running /\ t \in clicks
  /\ clicks' = clicks \ {t}
  /\ misroute' = (misroute \/ (NoticeLive(t) /\ ~(t \in up /\ "notifications" \in applied)))
  /\ UNCHANGED <<written, applied, owned, live, up, tray, trayClick, host,
                 placed, keptOnQuit>>

DeliverTray ==
  /\ Running /\ trayClick # "none"
  /\ trayClick' = "none"
  /\ misroute' = (misroute \/ (TrayLive /\ ~(tray /\ trayClick = "current" /\ "tray" \in applied)))
  /\ UNCHANGED <<written, applied, owned, live, up, tray, host,
                 placed, clicks, keptOnQuit>>

\* Stop (SIGTERM, or the window closed): every notice is asked back under
\* the lock, and nothing is posted after; the process then ends. The ones
\* the system keeps are said in the log and stay until the app starts again.
Leave ==
  /\ Running
  /\ host' = "stopped"
  /\ \E kept \in SUBSET owned :
       /\ up' = kept /\ keptOnQuit' = (kept # {})
  /\ owned' = {} /\ live' = {} /\ tray' = FALSE
  /\ clicks' = {} /\ trayClick' = "none"
  /\ UNCHANGED <<written, applied, placed, misroute>>

\* Killed outright: its tray item goes with the process, its notices stay up
\* until it starts again.
Crash ==
  /\ Running
  /\ host' = "crashed"
  /\ owned' = {} /\ live' = {} /\ tray' = FALSE
  /\ clicks' = {} /\ trayClick' = "none"
  /\ UNCHANGED <<written, applied, up, placed, misroute, keptOnQuit>>

\* A misrouted click ends the run: it is already the finding.
Next == ~misroute /\ (
  \/ Install \/ Remove \/ Start \/ Apply \/ SetTray \/ ClearTray
  \/ Leave \/ Crash
  \/ \E k \in Kinds : Grant(k) \/ Revoke(k)
  \/ \E t \in Tags : Post(t) \/ Withdraw(t) \/ Retry(t) \/ ClickNotice(t)
                     \/ DeliverNotice(t)
  \/ ClickTray \/ DeliverTray)

Spec == Init /\ [][Next]_vars /\ WF_vars(Apply)

\* ---- Rules ----

NoticesOnlyWhenGranted == live # {} => "notifications" \in applied
TrayOnlyWhenGranted == tray => "tray" \in applied
\* Nothing of the app's is on screen that its host has forgotten.
UpIsOwnedWhileRunning == Running => up \subseteq owned
WithinLimits == Cardinality(owned) <= MaxShown
NothingAfterLeaving ==
  host = "stopped" => ((up = {} \/ keptOnQuit) /\ ~tray)
UninstallLeavesNothing ==
  ~placed => (~tray /\ (up = {} \/ keptOnQuit \/ host = "crashed"))
NoMisroute == ~misroute

\* A revoke reaches the running app: while it keeps running, it stops acting
\* on what was taken away.
RevokeTakesEffect ==
  \A k \in Kinds :
    [](Running /\ k \in applied /\ k \notin written
         ~> (k \notin applied \/ k \in written \/ ~Running))

====
