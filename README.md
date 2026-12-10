# Distribution.WBSps.ca

The DISTRIBUTION rack of the Ward-Beck XTM (the footer's OUTPUTS drop-up): ten DAs (distribution amplifiers for
streams), DA and DA 2 … DA 10, one rack.

A DA takes one stream, any width (1 … 64 channels): a SAP or RAVENNA stream heard on the network, or one of the
Tap's own transmitters. It makes eight outputs of it. No audio is copied: each output is the **same stream announced
again under a new SDP**, with the same `c=` multicast group and `m=` port, and with

| | |
|---|---|
| `s=` | the output's own name (default `<source> <n>`; named on the module) |
| `o=` | its own session id, so a receiver sees eight sessions, not one |
| `i=` | the source's `i=`, then `Distributed by DA.2 OUT 3 from <source>` |

The outputs are announced on SAP, RAVENNA and / or NMOS. When the source's SDP changes, its outputs are announced
again; when the source is gone, they are withdrawn.

| On the DA | |
|---|---|
| INPUT | the stream it distributes, on a dot-matrix screen: green while that stream is heard (its multicast group and port under it), red otherwise; a click lists the streams, grouped SAP / RAVENNA / THIS TAP |
| OUTPUTS 1 … 8 | a screen with the output's name (a click opens the dot keyboard to name it; ENTER with nothing brings the default back), green while it is announced, red while not; the key beside it switches that output on or off |
| ANNOUNCE | SAP · RAV · NMOS: where the outputs are announced (SAP; RAVENNA by Bonjour + RTSP; the Tap's NMOS node as IS-04 senders) |

The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) does the announcing
(this repo's `rust/`, crate `wbs-dist`, `/api/dist`, through the Tap's Discovery). `web/index.ts` draws and drives the rack, `web/dist.ts` polls the TAP (once a second, only while the rack is on
screen), and `web/distribution.css` styles the screens and keys. Rest the pointer on any control for its API call.

## Layout

The face and the engine go together, one repo:

| | |
|---|---|
| `web/` | the XTM face, mounted in [XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca) as `Distribution.WBSps.ca/` |
| `rust/` | the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) plugin (crate `wbs-dist`, `/api/dist`), mounted in the Tap as `modules/Distribution.WBSps.ca/` and built in its workspace: it keeps the DAs (`dist.json`) and hands their outputs to the Tap's Discovery to announce (its service: `sources`, `put_owned`, `owned`) |

Test procedure and link check: [TEST.md](TEST.md).

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (1@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
