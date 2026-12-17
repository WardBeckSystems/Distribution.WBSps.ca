# M605N DISTRIBUTION

The DISTRIBUTION bucket of the Ward-Beck XTM: ten M605N DAs (distribution amplifiers for
streams), M605N and M605N 2 … M605N 10. The number comes from the M605, the Audio Distribution Amplifier of the
Ward-Beck catalogue: one input, many outputs.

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
| `i=` | The `i=` of the source, then `Distributed by M605N.2 OUT 3 from <source>` |

The outputs are announced on SAP, RAVENNA and / or NMOS. When the SDP of the source changes, its outputs are
announced again. When the source is gone, they are withdrawn.

## How to use

1. Find a stream at INPUT. Any stream that the Tap hears, or that it sends, is in the list. When the
   stream is heard, its address and port show below the screen.
2. Choose at ANNOUNCE how receivers find the outputs: SAP, RAV (RAVENNA) or NMOS. SAP is on at the start.
3. All eight outputs are on at the start. The number key next to a name switches that output off or on.
4. Push a name to type a better one, for example the name of the room that listens.
5. A lit lamp at the left of a name: that output is on the network. On the receiver, pick the stream by that name.

A dark lamp and a dim name: the output is not announced. Rest the pointer on the name to see why. If a key shows the yellow alarm TEST MODE, put TEST MODE on
in the Tap first: until then it announces nothing.

## Controls

| Control | What it does |
|---|---|
| INPUT | The stream that the DA distributes, on a dot-matrix screen. Green while the stream is heard (its multicast group and port show below it), else red. A click lists the streams, in the groups SAP / RAVENNA / THIS TAP. |
| OUTPUTS 1 … 8 | A screen with the name of the output. A click opens the dot keyboard to name it; ENTER with no text gives the default name again. While the output is announced, the lamp at its left is lit and the name is green and bright; else the lamp is dark and the name red and dim, so that it also shows in the looks with one screen colour. The key next to it switches that output on or off. |
| ANNOUNCE | SAP · RAV · NMOS: where the outputs are announced (SAP; RAVENNA by Bonjour + RTSP; the NMOS node of the Tap as IS-04 senders). |

Rest the pointer on a control to see its API call. Without the Tap, the modules are dim. The bucket polls once a
second, and only while it shows.

## API

```
GET  /api/dist                 {das: {DA: {…, outs: [8]}}, sources: [...], outs: 8, dry_run, refused}
POST /api/dist {id, from?: <source key> | "", sap?, ravenna?, nmos?}
               {id, out: 1…8, name?: text ("" = the default), on?: bool}
```

The ids are DA, DA.2 … DA.99 (the bucket: DA … DA.10); the face and the labels show them as M605N, M605N 2 ….
The ids did not change with the model number, so a client of the API needs no change. The Tap keeps them in `dist.json` next to its log. A Tap
whose install profile must not transmit, or with TEST MODE off, refuses a body that starts an output (409
`{"refused"}`), and `refused` tells why. The INPUT screen or the key that sent it shows the yellow dot alarm
**TEST MODE** until `refused` is null again. The registry
parameters (IS-07, IS-12, the API card, LOGIC) are `dist/<n>/input`, `sap`, `ravenna`, `nmos`, and
`dist/<n>/out/<k>/on`, `name`.

## Files

| File | Job |
|---|---|
| `module.json` | The card of the module: its board, this README and the checks read it |
| `web/index.ts` | The bucket (`DistributionView`): draws the ten DAs, handles the picks, keys and names, gives the API hover cards |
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

## Reuse it

- **The SDP copier alone.** `wbs_dist::copy_sdp` is text in, text out: no network and no state. Give it the SDP of a
  stream, and it gives the same stream under a new name and session. Its doc comment has an example that the test runs.
- **The whole DA, in a Tap.** Call `wbs_dist::plug()` in a host that has the plugins `wbs-aes67` and Discovery: the DA
  takes its sources from them, and Discovery announces the outputs.
- **From other software.** Use the API above, or the registry parameters `dist/…`.
- **The face.** `DistributionView` in `web/index.ts` draws the bucket into an element; `web/dist.ts` is the client
  alone. Both import shared files of the XTM (`../../src/…`), so they build inside it.

## Test

Test procedure and link check: [TEST.md](TEST.md).

## Licence

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
