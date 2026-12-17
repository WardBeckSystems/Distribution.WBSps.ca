/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The DISTRIBUTION bucket: ten M605N DAs, one bucket (the Tap's ids: DA, DA.2 … DA.10). Each DA has:
 *
 *   INPUT     The stream that it distributes, any width: a SAP or RAVENNA stream on the network, or one of the
 *             transmitters of this TAP. Its screen is green while the stream is heard. A click lists the streams.
 *   OUTPUTS   Eight: the same stream announced again, each under its own SDP (its own name, its own session).
 *             Each output has a screen with its name (a click opens the keyboard to name it; ENTER with no text
 *             gives the default). While the output is announced, the lamp at its left is lit and the screen is
 *             green and bright; else the lamp is dark and the screen red and dim (some looks draw red and
 *             green in one colour). The key next to it switches that output on or off.
 *   ANNOUNCE  Where the outputs are announced: SAP, RAVENNA, NMOS.
 *
 * The TAP does the work (rust/ of this repo → /api/dist). No audio is copied: a receiver that takes an output takes
 * the multicast of the source.
 *
 * Why: the user asked for it (user, 2026-12-04: "a new module called DISTRIBUTION … it takes in a single n channel
 * wide stream and makes n copies … so 8 outs … with new names … they are really the same stream … but with new SDPs
 * over top of them").
 *
 * Used by: src/app.ts (DistributionView).
 */

import { patchRack } from '../../src/modules/rack-patch';
import { registerApiHover, type ApiTarget } from '../../src/app/api-hover';
import { dotName } from '../../src/views/xtm/lib/dot-name';
import { openDotMenu, dotMenuOpenFrom, closeDotMenu, type DotChoice } from '../../src/views/xtm/lib/dot-select';
import { openDotKeyboard } from '../../src/views/xtm/lib/dot-keyboard';
import { keyRefused, paintRefused } from '../../src/views/xtm/lib/refused-key';
import { dist, OUTS, type Da } from './dist';

/** The ids of the rack: DA, DA.2 … DA.10. */
export const DA_IDS = Array.from({ length: 10 }, (_, i) => (i ? `DA.${i + 1}` : 'DA'));

/** Escapes text for HTML. */
const esc = (v: unknown): string =>
  String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));
/** Gives the model text of an id: "DA" → "M605N", "DA.2" → "M605N 2". Why: the Tap keeps the ids DA …; the face shows the model number. */
const model = (id: string) => id.replace(/^DA/, 'M605N').replace('.', ' ');
/** The shown names of the protocols of a source. */
const PROTO: Record<string, string> = { sap: 'SAP', ravenna: 'RAVENNA', mine: 'THIS TAP' };
/** The three ANNOUNCE keys: the field, the label, and the title. */
const KEYS: [keyof Pick<Da, 'sap' | 'ravenna' | 'nmos'>, string, string][] = [
  ['sap', 'SAP', 'Announce the outputs on SAP (239.255.255.255:9875)'],
  ['ravenna', 'RAV', 'Announce the outputs on RAVENNA (Bonjour + RTSP)'],
  ['nmos', 'NMOS', 'Put the outputs on the TAP\'s NMOS node (IS-04 senders)'],
];
/** Gives the facts of the input as text: channels, rate, encoding, group and port. */
const facts = (d: Da) => [d.channels ? `${d.channels} ch` : '', d.sample_rate ? `${d.sample_rate / 1000} kHz` : '', d.encoding ?? '', d.multicast_ip ? `${d.multicast_ip}:${d.port}` : ''].filter(Boolean).join(' · ');
/** Tells if an output is announced on one or more protocols. */
const live = (o: Da['outs'][number]) => o.on_sap || o.on_ravenna || o.on_nmos;

/** Draws the module of DA `id`: the input, the eight outputs and the ANNOUNCE keys. */
function moduleHtml(id: string): string {
  const d = dist.of(id);
  const idle = dist.online ? '' : ' ir-idle';
  const inName = !dist.online ? 'NO TAP' : d.from ? (d.from_name || d.from) : 'NO INPUT';
  const inTitle = !dist.online ? 'needs the Ward-Beck Audio Tap: it announces the outputs'
    : d.error ?? (d.from ? `${d.from_name} (${PROTO[d.protocol ?? ''] ?? d.protocol}) · ${facts(d)}` : 'Pick the stream to distribute');
  const legend = d.heard && d.channels ? `INPUT · ${d.channels} CH${d.sample_rate ? ` · ${d.sample_rate / 1000} kHz` : ''}` : 'INPUT';
  // The one stream that each output is: its multicast group and port (the outputs carry no audio of their own).
  const where = d.heard && d.multicast_ip ? `<span class="da-where" title="${esc(`Every output is this stream: ${d.multicast_ip}:${d.port}`)}">${dotName(d.multicast_ip, 11, '', 'green')}${dotName(`PORT ${d.port}`, 11, '', 'green')}</span>` : '';
  const outs = d.outs.slice(0, OUTS).map((o) => {
    const why = o.double ?? o.error ?? (live(o) ? `announced on ${[o.on_sap && 'SAP', o.on_ravenna && 'RAVENNA', o.on_nmos && 'NMOS'].filter(Boolean).join(', ')}` : o.on ? (d.from ? 'not announced yet' : 'no input') : 'off');
    return `<div class="da-row${live(o) ? ' da-live' : ''}">
      <i class="da-lamp${live(o) ? ' lit' : ''}" aria-hidden="true"></i>
      <span class="da-name" data-da-name="${id}" data-da-out="${o.out}" role="button" tabindex="0" title="${esc(`OUT ${o.out}: ${o.name} (${why}). Click to name it`)}">${dotName(o.name, 8, '', live(o) ? 'green' : 'red')}</span>
      <button type="button" class="wbs-key${o.on ? ' active' : ''}" data-da-on="${id}" data-da-out="${o.out}" aria-pressed="${o.on}" title="${esc(`OUT ${o.out} ${o.on ? 'on' : 'off'}`)}">${o.out}</button>
    </div>`;
  }).join('');
  const keys = KEYS.map(([k, l, t]) => `<button type="button" class="wbs-key${d[k] ? ' active' : ''}" data-da-key="${id}" data-da-k="${k}" aria-pressed="${d[k]}" title="${esc(t)}">${l}</button>`).join('');
  return `<section class="wbs-mod ir-mod da-mod" data-da="${id}" data-rack-units="1" aria-label="${esc(`${model(id)} Distribution`)}">
    <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>${esc(model(id))}</span></div>
    <div class="wbs-mod-does">Distribution</div>
    <div class="wbs-mod-grp da-in${idle}" data-title="${esc(legend)}">
      <span class="da-src" data-da-src="${id}" role="button" tabindex="0" title="${esc(inTitle)}">${dotName(inName, 8, '', dist.online && d.heard ? 'green' : 'red')}</span>
      ${where}
    </div>
    <div class="wbs-mod-grp da-outs${idle}" data-title="OUTPUTS">${outs}</div>
    <div class="wbs-mod-grp${idle}" data-title="ANNOUNCE"><div class="wbs-keys" style="--wbs-keys:3">${keys}</div></div>
  </section>`;
}

/** The DISTRIBUTION view: draws the ten DAs and handles the picks, keys and names. Why: src/app.ts builds each view through one class with `build()`. */
export class DistributionView {
  constructor(private el: HTMLElement) {}

  /** Draws the rack and adds the listeners and the API hover cards. */
  build(): this {
    dist.onChange(() => this.render());
    dist.watch(this.el); // Lazy: polls only while on the screen.
    this.render();
    this.el.addEventListener('click', (e) => this.click(e));
    this.el.addEventListener('keydown', (e) => { if ((e.key === 'Enter' || e.key === ' ') && (e.target as HTMLElement).matches('[data-da-src], [data-da-name]')) this.click(e); });
    registerApiHover((el) => this.apiOf(el));
    return this;
  }

  /** Draws the rack again, but not while a list or the keyboard is open. */
  private render(): void {
    if (document.querySelector('.dm-menu, .dm-kbd-back')) return; // A list or the keyboard open on a screen stops the draw.
    // Only the modules that changed are drawn again (src/modules/rack-patch.ts).
    patchRack(this.el, `<div class="wbs-bay ir-bay da-bay">${DA_IDS.map(moduleHtml).join('')}</div>`);
    // TEST MODE (Tap #10): the refused keys keep their yellow alarm until the Tap refuses nothing.
    paintRefused(this.el, dist.online ? dist.refused : undefined);
  }

  /** Handles a click (or ENTER / space) on a screen or key: the source list, the keyboard, an output switch or an ANNOUNCE key. */
  private click(e: Event): void {
    const t = e.target as HTMLElement;
    const src = t.closest<HTMLElement>('[data-da-src]');
    if (src) {
      e.preventDefault();
      if (dotMenuOpenFrom(src)) { closeDotMenu(); return; }
      if (!dist.online) return;
      const id = src.dataset.daSrc!;
      const choices: DotChoice[] = [{ value: '', label: 'NO INPUT' }, ...dist.sources.map((s) => ({
        value: s.key, label: `${s.name}${s.channels ? ` (${s.channels})` : ''}`, group: PROTO[s.protocol] ?? s.protocol.toUpperCase(),
        title: [s.multicast_ip && `${s.multicast_ip}:${s.port}`, s.sample_rate && `${s.sample_rate / 1000} kHz`].filter(Boolean).join(' · '),
      }))];
      openDotMenu(src, choices, dist.of(id).from, (v) => dist.set(id, { from: v }, this.refusedAt(`[data-da-src="${id}"]`)), undefined, `${model(id)} input`);
      return;
    }
    const nm = t.closest<HTMLElement>('[data-da-name]');
    if (nm) {
      e.preventDefault();
      if (!dist.online) return;
      const id = nm.dataset.daName!, out = +nm.dataset.daOut!;
      const o = dist.of(id).outs[out - 1];
      openDotKeyboard({
        title: `${model(id)} OUT ${out}`, value: o?.named ? o.name : '', max: 24,
        words: Object.values(dist.das).flatMap((d) => d.outs.filter((x) => x.named).map((x) => x.name)),
        done: (v) => { dist.set(id, { out, name: v }); },
      });
      return;
    }
    const on = t.closest<HTMLElement>('button[data-da-on]');
    if (on) {
      const id = on.dataset.daOn!, out = +on.dataset.daOut!;
      dist.set(id, { out, on: !dist.of(id).outs[out - 1]?.on }, this.refusedAt(`button[data-da-on="${id}"][data-da-out="${out}"]`));
      return;
    }
    const key = t.closest<HTMLElement>('button[data-da-key]');
    if (key) {
      const id = key.dataset.daKey!, k = key.dataset.daK as 'sap' | 'ravenna' | 'nmos';
      dist.set(id, { [k]: !dist.of(id)[k] }, this.refusedAt(`button[data-da-key="${id}"][data-da-k="${k}"]`));
    }
  }

  /** Gives the callback that puts the yellow dot alarm on key `sel` when the Tap refuses its change. Why: TEST MODE off (Tap #10). */
  private refusedAt(sel: string): (why: string) => void {
    return (why) => keyRefused(this.el, sel, why);
  }

  /** Gives the Audio Tap call of a DA control, for the card that a resting pointer opens (src/app/api-hover.ts). */
  private apiOf(el: Element): ApiTarget | null {
    if (!this.el.contains(el)) return null;
    const h = el as HTMLElement;
    const id = h.dataset?.daSrc ?? h.dataset?.daName ?? h.dataset?.daOn ?? h.dataset?.daKey;
    if (!id) return null;
    const d = dist.of(id);
    const module = `${model(id)} Distribution`;
    const does = 'One stream, any width, announced again as eight outputs: the same multicast under new SDPs (own name, own session)';
    const at = (body: Record<string, unknown>, control: string, value: string, range: string, read: string): ApiTarget =>
      ({ module, does, control, value, range, method: 'POST', path: '/api/dist', body: { id, ...body }, read: `/api/dist → das["${id}"]${read}` });
    if (h.dataset.daSrc) return at({ from: d.from || '<source key>' }, 'INPUT', d.from_name || 'nothing', 'a key from GET /api/dist → sources; "" nothing', '.from');
    const out = +(h.dataset.daOut ?? 0);
    const o = d.outs[out - 1];
    if (h.dataset.daName && o) return at({ out, name: o.name }, `OUT ${out} name`, o.name, 'text, up to 64; "" the default', `.outs[${out - 1}].name`);
    if (h.dataset.daOn && o) return at({ out, on: !o.on }, `OUT ${out}`, o.on ? 'on' : 'off', 'true | false', `.outs[${out - 1}].on`);
    const k = h.dataset.daK as 'sap' | 'ravenna' | 'nmos' | undefined;
    if (k) return at({ [k]: !d[k] }, k === 'ravenna' ? 'RAVENNA' : k.toUpperCase(), String(d[k]), 'true | false', `.${k}`);
    return null;
  }
}
