---- MODULE BrowserProfile ----
\* One kept browser profile on the desktop, shared by every browser tab and
\* the SSO pop-ups they open. It keeps sign-ins across restarts and parking.
\*
\* Owners:
\*   - the native browser host owns live views, each view's installed content
\*     rules, and the network setup applied to the profile's store;
\*   - the browser policy owns `allowed` and the wanted network setup `cfg`;
\*   - the profile store owns `signedIn`.
\* wry cannot pause a view's network in place, so the host closes views
\* instead: closing keeps the store and its sign-ins, and tabs reopen.
\*   - The proxy belongs to the whole store on every OS (macOS data store,
\*     WebView2 environment arguments, WebKitGTK context). A new setup closes
\*     every view in the same main-thread turn; it is applied with no view
\*     open; tabs reopen on the same store.
\*   - Content rules compile asynchronously. When the allowlist shrinks, every
\*     view closes in the same turn; a view reopens built with no URL, gets
\*     the current rules installed, then loads.
\* SignInKept is an assumption the model only restates (only Wipe writes
\* signedIn): the evidence for it is the per-OS restart/park/network tests.
EXTENDS Naturals

Hosts == {"a", "b"}
MaxCfg == 1

VARIABLES tab, host, popup, popHost, rules, cfg, storeCfg, viewCfg, allowed, signedIn, clearing, badFetch, lostSignIn
vars == <<tab, host, popup, popHost, rules, cfg, storeCfg, viewCfg, allowed, signedIn, clearing, badFetch, lostSignIn>>

Blank == "blank"
Views == tab = "live" \/ popup

TypeOK ==
  /\ tab \in {"closed", "live"}
  /\ host \in Hosts \cup {Blank} /\ popHost \in Hosts \cup {Blank}
  /\ popup \in BOOLEAN
  /\ rules \subseteq Hosts /\ allowed \subseteq Hosts
  /\ cfg \in 0..MaxCfg /\ storeCfg \in 0..MaxCfg /\ viewCfg \in 0..MaxCfg
  /\ signedIn \in BOOLEAN
  /\ clearing \in {"idle", "closing", "wiping"}
  /\ badFetch \in BOOLEAN /\ lostSignIn \in BOOLEAN

Init ==
  /\ tab = "closed" /\ host = Blank /\ popup = FALSE /\ popHost = Blank
  /\ rules = Hosts /\ cfg = 0 /\ storeCfg = 0 /\ viewCfg = 0
  /\ allowed = Hosts /\ signedIn = FALSE /\ clearing = "idle"
  /\ badFetch = FALSE /\ lostSignIn = FALSE

\* Closing every view: tabs park (a parked tab reopens with Open).
CloseViews == tab' = "closed" /\ host' = Blank /\ popup' = FALSE /\ popHost' = Blank

Keep == <<cfg, storeCfg, allowed, signedIn, clearing, badFetch>>

\* Build with no URL, install the current rules, then load.
Open(h) ==
  /\ tab = "closed" /\ clearing = "idle" /\ storeCfg = cfg
  /\ tab' = "live" /\ rules' = allowed /\ viewCfg' = storeCfg
  /\ h \in allowed /\ host' = h
  /\ UNCHANGED <<popup, popHost>> /\ UNCHANGED Keep

\* Top-frame navigations and redirects are checked against installed rules.
Navigate(h) ==
  /\ tab = "live" /\ h \in rules
  /\ host' = h
  /\ UNCHANGED <<tab, popup, popHost, rules, viewCfg>> /\ UNCHANGED Keep

\* A page fetches a subresource through its store's network setup; only the
\* installed rules stand in the way.
Fetch(h) ==
  /\ Views /\ h \in rules
  /\ badFetch' = (badFetch \/ h \notin allowed \/ storeCfg # cfg)
  /\ UNCHANGED <<tab, host, popup, popHost, rules, cfg, storeCfg, viewCfg, allowed, signedIn, clearing>>

SignIn ==
  /\ Views /\ clearing = "idle"
  /\ signedIn' = TRUE
  /\ UNCHANGED <<tab, host, popup, popHost, rules, cfg, storeCfg, viewCfg, allowed, clearing, badFetch>>

OpenPopup(h) ==
  /\ tab = "live" /\ ~popup /\ h \in rules
  /\ popup' = TRUE /\ popHost' = h
  /\ UNCHANGED <<tab, host, rules, viewCfg>> /\ UNCHANGED Keep

\* SSO pop-ups redirect across hosts.
PopupNavigate(h) ==
  /\ popup /\ h \in rules
  /\ popHost' = h
  /\ UNCHANGED <<tab, host, popup, rules, viewCfg>> /\ UNCHANGED Keep

\* window.close() from the page, or the person closes it (needs a close hook).
ClosePopup ==
  /\ popup
  /\ popup' = FALSE /\ popHost' = Blank
  /\ UNCHANGED <<tab, host, rules, viewCfg>> /\ UNCHANGED Keep

\* Parking or closing a tab destroys its view and its pop-up, not the store.
Park ==
  /\ tab = "live"
  /\ CloseViews
  /\ UNCHANGED <<rules, viewCfg>> /\ UNCHANGED Keep

\* App restart: views go, the store and its sign-ins stay.
Restart ==
  /\ Views
  /\ CloseViews
  /\ UNCHANGED <<rules, viewCfg>> /\ UNCHANGED Keep

ChangeNetwork ==
  /\ cfg < MaxCfg
  /\ cfg' = cfg + 1
  /\ CloseViews
  /\ UNCHANGED <<rules, storeCfg, viewCfg, allowed, signedIn, clearing, badFetch>>

ApplyNetwork ==
  /\ storeCfg # cfg /\ ~Views
  /\ storeCfg' = cfg
  /\ UNCHANGED <<tab, host, popup, popHost, rules, cfg, viewCfg, allowed, signedIn, clearing, badFetch>>

Shrink(h) ==
  /\ h \in allowed
  /\ allowed' = allowed \ {h}
  /\ CloseViews
  /\ UNCHANGED <<rules, cfg, storeCfg, viewCfg, signedIn, clearing, badFetch>>

\* Growing needs no close: until new rules are installed, views are stricter.
Grow(h) ==
  /\ h \notin allowed
  /\ allowed' = allowed \cup {h}
  /\ UNCHANGED <<tab, host, popup, popHost, rules, cfg, storeCfg, viewCfg, signedIn, clearing, badFetch>>

InstallRules ==
  /\ rules # allowed
  /\ rules' = allowed
  /\ UNCHANGED <<tab, host, popup, popHost, viewCfg>> /\ UNCHANGED Keep

StartClear ==
  /\ clearing = "idle"
  /\ clearing' = "closing"
  /\ CloseViews
  /\ UNCHANGED <<rules, cfg, storeCfg, viewCfg, allowed, signedIn, badFetch>>

ClosedAll ==
  /\ clearing = "closing" /\ ~Views
  /\ clearing' = "wiping"
  /\ UNCHANGED <<tab, host, popup, popHost, rules, cfg, storeCfg, viewCfg, allowed, signedIn, badFetch>>

Wipe ==
  /\ clearing = "wiping"
  /\ signedIn' = FALSE /\ clearing' = "idle"
  /\ UNCHANGED <<tab, host, popup, popHost, rules, cfg, storeCfg, viewCfg, allowed, badFetch, lostSignIn>>

\* Any step other than Wipe that signs the person out is a lost sign-in.
Watch(A) == A /\ lostSignIn' = (lostSignIn \/ (signedIn /\ ~signedIn'))

Next ==
  \/ Watch(\E h \in Hosts : Open(h) \/ Navigate(h) \/ Fetch(h) \/ OpenPopup(h)
        \/ PopupNavigate(h) \/ Shrink(h) \/ Grow(h))
  \/ Watch(SignIn \/ ClosePopup \/ Park \/ Restart \/ ChangeNetwork
        \/ ApplyNetwork \/ InstallRules \/ StartClear \/ ClosedAll)
  \/ Wipe

Spec == Init /\ [][Next]_vars

\* No page, tab or pop-up, ever fetches from a host outside the allowlist or
\* through a network setup the policy has replaced.
FetchesSafe == ~badFetch
\* Every page on screen is on an allowed host.
AllowedOnly ==
  /\ (tab = "live" /\ host # Blank) => host \in allowed
  /\ (popup /\ popHost # Blank) => popHost \in allowed
\* No open view runs on a network setup other than the one it was built on.
FreshNetwork == Views => viewCfg = storeCfg
\* A pop-up never outlives the tab view that owns it.
PopupOwned == popup => tab = "live"
\* Site data is wiped only with no view open on the store.
WipeAlone == clearing = "wiping" => ~Views
\* Only "Sign out of all sites" signs the person out (assumption, see top).
SignInKept == ~lostSignIn
====
