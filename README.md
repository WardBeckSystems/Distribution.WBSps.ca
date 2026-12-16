# Distribution.WBSps.ca: the DISTRIBUTION bucket

The DISTRIBUTION bucket of the Ward-Beck XTM: ten DAs (distribution amplifiers for streams), DA and DA 2 … DA 10, one
bucket.

- The XTM shows it under **OUTPUTS → DISTRIBUTION**.
- The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) does the announcing (crate
  `wbs-dist`, `/api/dist`, through the Discovery of the Tap).
- The user asked for it (user, 2026-12-04: "takes in a single n channel wide stream and makes n copies … so 8 outs …
  with new names … they are really the same stream … but with new SDPs over top of them").

A DA takes one stream of any width (1 … 64 channels): a SAP or RAVENNA stream on the network, or one of the
transmitters of the Tap. It makes eight outputs of it. No audio is copied: each output is the **same stream,
announced again under a new SDP**, with the same `c=` multicast group and `m=` port, and with:

| Field | Value |
|---|---|
| `s=` | The name of the output (default `<source> <n>`; the user can name it on the module) |
| `o=` | Its own session id, so a receiver sees eight sessions, not one |
| `i=` | The `i=` of the source, then `Distributed by DA.2 OUT 3 from <source>` |

The outputs are announced on SAP, RAVENNA and / or NMOS. When the SDP of the source changes, its outputs are
announced again. When the source is gone, they are withdrawn.

## Controls

| Control | What it does |
|---|---|
| INPUT | The stream that the DA distributes, on a dot-matrix screen. Green while the stream is heard (its multicast group and port show below it), else red. A click lists the streams, in the groups SAP / RAVENNA / THIS TAP. |
| OUTPUTS 1 … 8 | A screen with the name of the output. A click opens the dot keyboard to name it; ENTER with no text gives the default name again. Green while the output is announced, else red. The key next to it switches that output on or off. |
| ANNOUNCE | SAP · RAV · NMOS: where the outputs are announced (SAP; RAVENNA by Bonjour + RTSP; the NMOS node of the Tap as IS-04 senders). |

Rest the pointer on a control to see its API call. Without the Tap, the modules are dim. The bucket polls once a
second, and only while it shows.

## API

```
GET  /api/dist                 {das: {DA: {…, outs: [8]}}, sources: [...], outs: 8, dry_run, refused}
POST /api/dist {id, from?: <source key> | "", sap?, ravenna?, nmos?}
               {id, out: 1…8, name?: text ("" = the default), on?: bool}
```

The ids are DA, DA.2 … DA.99 (the bucket: DA … DA.10). The Tap keeps them in `dist.json` next to its log. A Tap
whose install profile must not transmit, or with TEST MODE off, refuses a body that starts an output (409
`{"refused"}`), and `refused` tells why. The INPUT screen or the key that sent it shows the yellow dot alarm
**TEST MODE** until `refused` is null again. The registry
parameters (IS-07, IS-12, the API card, LOGIC) are `dist/<n>/input`, `sap`, `ravenna`, `nmos`, and
`dist/<n>/out/<k>/on`, `name`.

## Files

| File | Job |
|---|---|
| `web/index.ts` | The rack (`DistributionView`): draws the ten DAs, handles the picks, keys and names, gives the API hover cards |
| `web/dist.ts` | The client of `/api/dist` (one poll a second while the rack shows) |
| `web/distribution.css` | The look of the screens and keys |
| `rust/src/lib.rs` | The crate root: the DAs, the ids, the sources, the sync to Discovery, `start` |
| `rust/src/copy.rs` | The SDP of each output: session id, name, `i=`, signal path |
| `rust/src/api.rs` | GET and POST /api/dist, the devices list, `would_start` |
| `rust/src/store.rs` | `dist.json`: load (and the move from `discovery.json`) and save |
| `rust/src/plugin.rs` | Plugs the rack into the Tap: routes, devices, the install profile, parameters |
| `rust/build.rs` | Writes the endpoint catalogue of the plugin |
| `test/module-test.json` | The view, the models, the crate and the API keys that `tools/module-test.mjs` checks |

The repo has two clones: the XTM mounts it as `Distribution.WBSps.ca/` (for `web/`), and the Audio Tap mounts it as
`modules/Distribution.WBSps.ca/` and builds `rust/` in its workspace (the `plugin/` contract of the Tap). The DAs
give their outputs to the Discovery of the Tap to announce (its service: `sources`, `put_owned`, `owned`).

Test procedure and link check: [TEST.md](TEST.md).

## Licence

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
