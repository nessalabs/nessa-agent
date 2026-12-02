---- MODULE BrowserWindowCredential ----
\* What a browser signed in with a login link holds. The browser is the
\* person's window: it acts as the panel principal, the desktop window's
\* own, so it sees the same chats and may do what the window may do,
\* credential management included. Handing that out is administration, so
\* only the local operator may mint the code: a session whose credential
\* came from the operator's own paths (the owner's bootstrap or recovery,
\* or the panel's provisioning). An administrator issued over the product
\* protocol may not. A claim adds one window credential to the panel
\* principal on its own issue path, which never rotates the panel's own
\* credential. Provisioning the panel again rotates the principal, and so
\* ends every window credential with it.
EXTENDS Naturals, FiniteSets, Sequences
CONSTANTS MaxWindows

\* The sessions that can ask for a code, by how their credential was
\* issued: the owner (bootstrap), the desktop window (surface
\* provisioning), a browser window already signed in, an administrator
\* issued over the product protocol, and a member.
Minters == {"owner", "panel", "window", "productAdmin", "member"}
IssuanceOf(m) == CASE m = "owner" -> "bootstrap"
                   [] m = "panel" -> "surface_provision"
                   [] m = "window" -> "window_issue"
                   [] m = "productAdmin" -> "admin_issue"
                   [] m = "member" -> "admin_issue"
HoldsManage(m) == m # "member"

\* The policy's answer to "may this session mint a window code".
MayMint(m) == HoldsManage(m) /\ IssuanceOf(m) \in {"bootstrap", "owner_recovery", "surface_provision"}

\* The principal a claim's credential is issued to, and whether its issue
\* path rotates that principal's other credentials.
WindowPrincipal == "panel"
WindowRotates == FALSE

\* code: the minter of the waiting code, or "none". panelGen: which
\* provisioning of the panel's own credential is live. windows: each window
\* credential's principal, the panel generation it was issued under, and
\* whether it is live. Ghosts: mintedBy (who minted each window's code),
\* panelLost (a window issue ended the panel's own credential).
VARIABLES code, panelGen, panelLive, windows, mintedBy, panelLost
vars == <<code, panelGen, panelLive, windows, mintedBy, panelLost>>

Init == /\ code = "none" /\ panelGen = 0 /\ panelLive = TRUE
        /\ windows = <<>> /\ mintedBy = <<>> /\ panelLost = FALSE

Mint(m) ==
  /\ code = "none" /\ Len(windows) < MaxWindows
  /\ MayMint(m)
  /\ code' = m
  /\ UNCHANGED <<panelGen, panelLive, windows, mintedBy, panelLost>>

Claim ==
  /\ code # "none"
  /\ LET rotated == WindowRotates /\ WindowPrincipal = "panel"
     IN /\ windows' = Append(
              IF rotated
              THEN [i \in 1..Len(windows) |-> [windows[i] EXCEPT !.live = FALSE]]
              ELSE windows,
              [principal |-> WindowPrincipal, gen |-> panelGen, live |-> TRUE])
        /\ panelLive' = (panelLive /\ ~rotated)
        /\ panelLost' = (panelLost \/ (panelLive /\ rotated))
  /\ mintedBy' = Append(mintedBy, code)
  /\ code' = "none"
  /\ UNCHANGED panelGen

\* The panel's token file was missing: provisioning rotates every
\* credential the panel principal holds.
Provision ==
  /\ panelGen < 1
  /\ panelGen' = panelGen + 1
  /\ panelLive' = TRUE
  /\ windows' = [i \in 1..Len(windows) |->
                   IF windows[i].principal = "panel"
                   THEN [windows[i] EXCEPT !.live = FALSE]
                   ELSE windows[i]]
  /\ UNCHANGED <<code, mintedBy, panelLost>>

Revoke(i) ==
  /\ i \in 1..Len(windows) /\ windows[i].live
  /\ windows' = [windows EXCEPT ![i].live = FALSE]
  /\ UNCHANGED <<code, panelGen, panelLive, mintedBy, panelLost>>

Next == \/ \E m \in Minters: Mint(m)
        \/ Claim
        \/ Provision
        \/ \E i \in 1..MaxWindows: Revoke(i)

Spec == Init /\ [][Next]_vars

TypeOK == /\ code \in Minters \cup {"none"}
          /\ panelGen \in 0..1 /\ panelLive \in BOOLEAN
          /\ Len(windows) = Len(mintedBy) /\ Len(windows) <= MaxWindows

\* Only the local operator's sessions mint a code a window comes from.
OnlyLocalOperatorMints ==
  \A i \in 1..Len(mintedBy):
    IssuanceOf(mintedBy[i]) \in {"bootstrap", "owner_recovery", "surface_provision"}

\* A window never ends the desktop window's own credential.
WindowNeverRotatesPanel == ~panelLost

\* Every window acts as the panel principal: the same chats as the
\* desktop window.
WindowIsPanel == \A i \in 1..Len(windows): windows[i].principal = "panel"

\* Provisioning the panel again ends every window issued before it.
RotationEndsWindows ==
  \A i \in 1..Len(windows): windows[i].live => windows[i].gen = panelGen

====
