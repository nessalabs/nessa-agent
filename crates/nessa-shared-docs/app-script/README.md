# Moving a shared app's content, copied

`moved-copy.js` and `moved-copy-examples.json` are built in [nessa-pages](https://github.com/nessalabs/nessa-pages/tree/build/nessa-cloud/packages/app-script) and never edited here. A shared app's own script and the gateway run the same code, so both read an app's content the same way.

To take newer ones, run this in a checkout of nessa-pages:

```sh
cp packages/app-script/built/moved-copy.js packages/app-script/built/moved-copy-examples.json <this repository>/crates/nessa-shared-docs/app-script/
```

`src/infrastructure/app_moving.rs` runs the script. Its test gives it every example and expects the exact bytes the example names.
