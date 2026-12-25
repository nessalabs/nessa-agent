# The Nessa Cloud contract, copied

The source is [`contract/` in nessa-pages](https://github.com/nessalabs/nessa-pages/tree/build/nessa-cloud/contract). `generated/` is a copy and is never edited here.

To take a newer one, run this in a checkout of nessa-pages:

```sh
cd contract && pnpm copy <this repository>/crates/nessa-cloud-contract/generated
```

`tests/copy.rs` fails when a file in the copy differs from the digest it came with.
