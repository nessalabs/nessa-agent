# Live feeds: bytes that keep coming, from the gateway to whoever may see them

## User intent

Saurav, 2026-12-25: "sim-serve is the one i thin which provides this streaming
capability"
([#2978](https://github.com/nessalabs/nessa-agent/issues/2978)).

Saurav, 2026-12-27: "lets support this as a native thing but still yk we can do
the work so any plugin can get the same level of access as well".

A phone's picture is many large packets a second. Nessa's calls carry at most
64 KB each and share one connection with every chat. So a picture needs a way of
its own. It is made for anything live, and the phone is the first to use it.

## The pieces

| Piece | What it is |
| --- | --- |
| Source | What makes packets, one after another, until it ends. The gateway doesn't look inside them |
| Ticket | A secret that opens one feed once. A call such as `simulators.watch` answers it |
| Feed | A connection of its own that carries one source's packets to one reader |
| Reader | The window, or a program that uses Nessa's client. It says when it took a packet |

## Decisions

- **The call decides who may see it.** A source has no rights of its own. The
  call that gave the ticket was asked of Cedar as any call is, and the feed asks
  the same again while it runs.
- **The ticket is the first message, never in the address.** A page can't set
  headers on such a connection, and an address ends up in logs.
- **The reader sets the pace.** A browser takes in whatever it is sent and piles
  it up. So the reader says when it took a packet, and the source is not asked
  for more while three wait. serve-sim then makes fewer pictures by itself, so
  what is shown is late by three packets and the little the pipes between hold.
- **No packet is dropped.** Most are the difference from the one before, so
  leaving one out breaks the picture.
- **A plugin's page has no network.** The window holds the feed for it and hands
  over each packet the same way.

Rejected: packets inside the usual connection, since a large picture would hold
up every chat. The previews' connection, since it carries a page's own traffic
both ways and refuses a browser.

## How a feed goes

```mermaid
sequenceDiagram
    participant R as Reader
    participant G as Gateway
    participant S as Source
    R->>G: simulators.watch
    G->>S: open
    G-->>R: a ticket
    R->>G: a new connection, the ticket first
    loop until one of them ends it
        S-->>G: packet
        G-->>R: packet
        R->>G: took
    end
    Note over G: may it still be seen? asked every second
    G-->>R: closed, and why
```

## Requirements

- **FEED-001** [test]: A ticket opens its feed once, as the first message on `/live`, within 15 seconds. One that is unknown, used or late is answered with `not_found` and no packet.
  Required scenarios: once, unknown, late
- **FEED-002** [test]: Every packet arrives whole, in order and unchanged, as one binary message.
  Required scenarios: in-order
- **FEED-003** [test]: At most three packets wait for the reader. The source is asked for the next one only after the reader took one. A reader that takes none for 30 seconds is let go with `too_slow`.
  Required scenarios: three-wait, too-slow
- **FEED-004** [test]: A feed ends with `ended` when its source does (at once when the source is stopped, though packets wait), with `not_allowed` within about a second when its opener may no longer make the call that gave the ticket, and with `closing` when the gateway closes. The source is let go every time, also when the reader leaves or never comes.
  Required scenarios: source-ends, source-stopped, right-taken, gateway-closes, reader-leaves, never-comes
- **FEED-005** [test]: At most 32 feeds are open in all and 8 for one sign-in (a window, or a plugin), tickets that wait included. One more is refused with `busy` before its source is opened.
  Required scenarios: one-caller, everyone
- **FEED-006** [test]: A page from an address Nessa doesn't serve can't open a feed.
  Required scenarios: other-origin
- **FEED-007** [test]: Nessa's client hands over each packet and says it was taken once the reader is done with it. The reader is told once why a feed ended, also when it is still busy: what is left is then handed over without waiting, and the reason after it. One it closed itself is not told. When the client closes for good its feeds end with it, and their readers are told `lost`.
  Required scenarios: waits-for-the-reader, told-why, closed-by-reader, client-closes
- **FEED-008** [test]: A plugin's page opens a feed as any client does, though it has no network. Its feeds end when the page leaves, and it holds 8 at most.
  Required scenarios: page-reads, page-leaves, page-limit

## Cost

A packet of n bytes is copied O(n) at each step and never decoded. A feed holds
at most three packets and the one being read.

## Not here

- Bytes the other way, such as a finger that moves on the phone.
- A feed over Nessa's relay, from another computer. A simulator is on this one.
