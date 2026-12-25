# Outside dashboard

A small program outside Nessa. Without a key it shows its own count only. With
one it also asks Nessa, and once the key is revoked it says so and stops
asking.

Make a key in Settings › Advanced › Outside apps, then run this from the
repository root:

```sh
NESSA_KEY=<key> pnpm exec tsx packages/nessa-client/examples/outside-dashboard/main.ts
```

A call that failed with its connection has what closed it as its `cause`, so the
dashboard looks for `closeReason` there too. It reads the reason and not the class
of the error, because a bundle may hold a second copy of the client.
