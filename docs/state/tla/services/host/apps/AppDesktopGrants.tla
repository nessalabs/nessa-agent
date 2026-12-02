---- MODULE AppDesktopGrants ----
\* One installed app's notifications and tray item on this computer.
\*
\* Nessa writes the app's grants file; the app's own host process reads it
\* and is the one owner of what the app has up: its notices and its tray
\* item. Every post, tray change, grant apply and click runs under the host's
\* one lock, so a revoke applied after a post finds that post and takes it
\* back. A click the system delivers late is checked against what is up now.
EXTENDS FiniteSets, Naturals

CONSTANTS Tags, MaxShown, MaxGen

Kinds == {"notifications", "tray"}
Hosts == {"none", "running", "leaving", "stopped", "crashed"}

VARIABLES
  written,     \* the grants file, as Nessa last wrote it
  applied,     \* the grants the running host acts on
  shown,       \* the notices the host posted and has not taken back
  up,          \* the notices the system shows
  tray,        \* the host's tray item is up
  trayGen,     \* which tray menu is up: a click on an older one is stale
  host,        \* the app's process
  placed,      \* its launcher exists
  clicks,      \* notice clicks the system has not delivered yet
  trayClicks,  \* tray menu clicks, by the menu they were made on
  misroute     \* a click reached the page for something not up and granted

vars == <<written, applied, shown, up, tray, trayGen, host, placed,
          clicks, trayClicks, misroute>>

TypeOK ==
  /\ written \subseteq Kinds /\ applied \subseteq Kinds
  /\ shown \subseteq Tags /\ up \subseteq Tags
  /\ tray \in BOOLEAN /\ trayGen \in 0..MaxGen
  /\ host \in Hosts /\ placed \in BOOLEAN
  /\ clicks \subseteq Tags /\ trayClicks \subseteq 0..MaxGen
  /\ misroute \in BOOLEAN

Init ==
  /\ written = {} /\ applied = {}
  /\ shown = {} /\ up = {}
  /\ tray = FALSE /\ trayGen = 0
  /\ host = "none" /\ placed = FALSE
  /\ clicks = {} /\ trayClicks = {}
  /\ misroute = FALSE

Running == host = "running"

\* ---- Nessa ----

\* Install after the person's Install, which named what the app asks for.
Install ==
  /\ ~placed
  /\ placed' = TRUE
  /\ written' = Kinds
  /\ UNCHANGED <<applied, shown, up, tray, trayGen, host, clicks,
                 trayClicks, misroute>>

\* Settings turns one on or off. The file is written whole.
Grant(k) ==
  /\ placed /\ k \notin written
  /\ written' = written \cup {k}
  /\ UNCHANGED <<applied, shown, up, tray, trayGen, host, placed,
                 clicks, trayClicks, misroute>>

Revoke(k) ==
  /\ placed /\ k \in written
  /\ written' = written \ {k}
  /\ UNCHANGED <<applied, shown, up, tray, trayGen, host, placed,
                 clicks, trayClicks, misroute>>

\* Uninstall removes the launcher only once the app is not running.
Remove ==
  /\ placed /\ host \in {"none", "stopped", "crashed"}
  /\ placed' = FALSE /\ written' = {}
  /\ UNCHANGED <<applied, shown, up, tray, trayGen, host, clicks,
                 trayClicks, misroute>>

\* ---- The app's host ----

\* A start takes back whatever an earlier run of this app left up.
Start ==
  /\ placed /\ host \in {"none", "stopped", "crashed"}
  /\ host' = "running"
  /\ applied' = written
  /\ up' = {} /\ shown' = {} /\ tray' = FALSE
  /\ clicks' = {} /\ trayClicks' = {}
  /\ UNCHANGED <<written, trayGen, placed, misroute>>

\* The watch reads the file and applies it: what was taken away goes now.
Apply ==
  /\ Running /\ applied # written
  /\ applied' = written
  /\ IF "notifications" \in written
       THEN UNCHANGED <<shown, up>>
       ELSE /\ shown' = {} /\ up' = up \ shown
  /\ tray' = (tray /\ "tray" \in written)
  /\ UNCHANGED <<written, trayGen, host, placed, clicks, trayClicks,
                 misroute>>

PostAllowed(t) == "notifications" \in applied

\* The page asks for a notice. Refused unless granted. A full list makes
\* room by taking one back (the host takes the oldest).
Post(t) ==
  /\ Running /\ PostAllowed(t)
  /\ IF t \in shown \/ Cardinality(shown) < MaxShown
     THEN shown' = shown \cup {t} /\ up' = up \cup {t}
     ELSE \E e \in shown :
            /\ shown' = (shown \ {e}) \cup {t}
            /\ up' = (up \ {e}) \cup {t}
  /\ UNCHANGED <<written, applied, tray, trayGen, host, placed, clicks,
                 trayClicks, misroute>>

Withdraw(t) ==
  /\ Running /\ t \in shown
  /\ shown' = shown \ {t} /\ up' = up \ {t}
  /\ UNCHANGED <<written, applied, tray, trayGen, host, placed,
                 clicks, trayClicks, misroute>>

SetTray ==
  /\ Running /\ "tray" \in applied /\ trayGen < MaxGen
  /\ tray' = TRUE /\ trayGen' = trayGen + 1
  /\ UNCHANGED <<written, applied, shown, up, host, placed, clicks,
                 trayClicks, misroute>>

ClearTray ==
  /\ Running /\ tray
  /\ tray' = FALSE
  /\ UNCHANGED <<written, applied, shown, up, trayGen, host, placed,
                 clicks, trayClicks, misroute>>

\* The person clicks; the system hands it over later, on its own thread.
ClickNotice(t) ==
  /\ t \in up
  /\ clicks' = clicks \cup {t}
  /\ UNCHANGED <<written, applied, shown, up, tray, trayGen, host,
                 placed, trayClicks, misroute>>

ClickTray ==
  /\ Running /\ tray
  /\ trayClicks' = trayClicks \cup {trayGen}
  /\ UNCHANGED <<written, applied, shown, up, tray, trayGen, host,
                 placed, clicks, misroute>>

NoticeLive(t) == t \in shown /\ "notifications" \in applied
TrayLive(g) == tray /\ g = trayGen /\ "tray" \in applied

\* A delivered click reaches the page only for what is up and granted now.
DeliverNotice(t) ==
  /\ Running /\ t \in clicks
  /\ clicks' = clicks \ {t}
  /\ misroute' = (misroute \/ (NoticeLive(t) /\ ~(t \in shown /\ "notifications" \in applied)))
  /\ UNCHANGED <<written, applied, shown, up, tray, trayGen, host,
                 placed, trayClicks>>

DeliverTray(g) ==
  /\ Running /\ g \in trayClicks
  /\ trayClicks' = trayClicks \ {g}
  /\ misroute' = (misroute \/ (TrayLive(g) /\ ~(tray /\ g = trayGen /\ "tray" \in applied)))
  /\ UNCHANGED <<written, applied, shown, up, tray, trayGen, host,
                 placed, clicks>>

\* Stop (SIGTERM, or the window closed): everything is taken back under the
\* lock, and nothing is posted after.
Leave ==
  /\ Running
  /\ host' = "leaving"
  /\ shown' = {} /\ up' = up \ shown /\ tray' = FALSE
  /\ clicks' = {} /\ trayClicks' = {}
  /\ UNCHANGED <<written, applied, trayGen, placed, misroute>>

Exit ==
  /\ host = "leaving"
  /\ host' = "stopped"
  /\ UNCHANGED <<written, applied, shown, up, tray, trayGen, placed,
                 clicks, trayClicks, misroute>>

\* Killed outright: its tray item goes with the process, its notices stay up
\* until it starts again.
Crash ==
  /\ Running
  /\ host' = "crashed"
  /\ shown' = {} /\ tray' = FALSE
  /\ clicks' = {} /\ trayClicks' = {}
  /\ UNCHANGED <<written, applied, up, trayGen, placed, misroute>>

Next ==
  \/ Install \/ Remove \/ Start \/ Apply \/ SetTray \/ ClearTray
  \/ Leave \/ Exit \/ Crash
  \/ \E k \in Kinds : Grant(k) \/ Revoke(k)
  \/ \E t \in Tags : Post(t) \/ Withdraw(t) \/ ClickNotice(t)
                     \/ DeliverNotice(t)
  \/ ClickTray
  \/ \E g \in 0..MaxGen : DeliverTray(g)

Spec == Init /\ [][Next]_vars /\ WF_vars(Apply)

\* ---- Rules ----

NoticesOnlyWhenGranted == shown # {} => "notifications" \in applied
TrayOnlyWhenGranted == tray => "tray" \in applied
UpIsShownWhileRunning == Running => up = shown
WithinLimits == Cardinality(shown) <= MaxShown
NothingAfterLeaving == host \in {"leaving", "stopped"} => (up = {} /\ ~tray)
UninstallLeavesNothing == ~placed => (~tray /\ (up = {} \/ host = "crashed"))
NoMisroute == ~misroute

\* A revoke reaches the running app: while it keeps running, it stops acting
\* on what was taken away.
RevokeTakesEffect ==
  \A k \in Kinds :
    [](Running /\ k \in applied /\ k \notin written
         ~> (k \notin applied \/ k \in written \/ ~Running))

====
