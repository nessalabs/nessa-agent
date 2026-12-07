# Follow-up in an open shared chat

The [shared-chat stress step](../../scripts/stress-steps/sharedChat.mjs) opens
the follower's transcript, waits for the first sync, and sends a unique
follow-up from the grantor. It checks for one copy in the retained view and
one visible copy in the open pane. It also checks that the follower cannot
send to the grantor and that unsharing removes the chat.

Production desktop build, Linux x86_64, bundled Playwright browsers, columns
layout, seed 1. The selected plan consisted of `sharedChat`.

```text
ok    001 sharedChat [chromium columns]
ok    001 sharedChat [webkit columns]
conversation-stress: 10/10 held
```

![Open shared chat showing the new follow-up in Chromium](follow-up-chromium.jpg)

![Open shared chat showing the new follow-up in WebKit](follow-up-webkit.jpg)
