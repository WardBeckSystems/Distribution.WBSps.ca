# Test: DISTRIBUTION

Ten DAs: one stream in, eight outputs, each the same stream announced again under its own SDP.

## Automated

From the XTM ([XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca), where this repo is a submodule):

```sh
node tools/module-test.mjs Distribution.WBSps.ca
```

It runs what [test/module-test.json](test/module-test.json) lists:

- links: every link in this repo's Markdown and HTML resolves, files tracked by git, `#anchors` on their headings
- rust: `cargo test` of `wbs-dist` in the Audio Tap's checkout
- browser: the XTM built and opened headless, OUTPUTS → DISTRIBUTION pressed: at least 10 modules; DA, DA 10 shown; `.da-row`; no part spilling out of a module, no script error
- api (when the Tap answers on :8467, GET only): `/api/dist` answers 200 JSON with the listed keys

Exit 0: every part passed or was skipped. A failure says why under the summary table; the screenshot is in the scratch folder.

## By hand

Start the Audio Tap (`http://localhost:8467`) and open the XTM.

1. Open OUTPUTS → DISTRIBUTION. Click a DA's INPUT screen and pick a stream (SAP / RAVENNA / THIS TAP): green while it is heard, with its group and port.
2. Press an OUTPUT key: its screen goes green while announced. A receiver elsewhere sees a new session with the output's name (`s=`) and its own `o=`.
3. Click an output's screen, type a name, Enter; Enter with nothing brings the default back.
4. Switch ANNOUNCE SAP / RAV / NMOS: the outputs appear where they are announced.
5. Stop the source: its outputs are withdrawn and the screens go red.

## Links

[.github/workflows/links.yml](.github/workflows/links.yml) checks every Markdown link on each push, pull request and weekly
(two at a time; a 429 counts as fine). Outside links from here: add `--external` to the command above.
