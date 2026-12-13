/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The client of the DAs of the DISTRIBUTION rack. The Ward-Beck Audio Tap runs them (rust/ of this repo,
 * /api/dist): one stream in, eight outputs that are the same stream, announced again under new SDPs (own name, own
 * session).
 *
 * The client polls once a second while the tab shows (there are no meters here). A change shows at once and goes to
 * the TAP. The reply gives the state of that DA from the TAP.
 *
 * Why a separate file: the TAP client is apart from the face. Used by: index.ts.
 */

import { ShownTimer } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';
import { refusedOf } from '../../src/views/xtm/lib/refused-key';

/** The address of the TAP. */
const DAEMON = tapBase();

/** One output of a DA, as GET /api/dist gives it. */
export interface DaOut {
  out: number; name: string; named: boolean; on: boolean;
  on_sap: boolean; on_ravenna: boolean; on_nmos: boolean;
  double: string | null; error: string | null; sdp: string | null;
}
/** One DA, as GET /api/dist gives it. */
export interface Da {
  id: string; from: string; from_name: string; heard: boolean; protocol: string | null;
  multicast_ip: string | null; port: number | null; encoding: string | null; sample_rate: number | null; channels: number | null;
  sap: boolean; ravenna: boolean; nmos: boolean; error: string | null;
  outs: DaOut[];
}
/** A stream that a DA can take, as GET /api/dist gives it. */
export interface DaSource { key: string; name: string; protocol: string; multicast_ip: string | null; port: number | null; channels: number | null; sample_rate: number | null }

/** The number of outputs of each DA. */
export const OUTS = 8;

/** Makes a DA before the TAP answers: no input, eight outputs on, SAP. Why: the face draws before the first answer. */
export const fresh = (id: string): Da => ({
  id, from: '', from_name: '', heard: false, protocol: null, multicast_ip: null, port: null, encoding: null, sample_rate: null, channels: null,
  sap: true, ravenna: false, nmos: false, error: null,
  outs: Array.from({ length: OUTS }, (_, k) => ({ out: k + 1, name: `OUT ${k + 1}`, named: false, on: true, on_sap: false, on_ravenna: false, on_nmos: false, double: null, error: null, sdp: null })),
});

/** The poller and sender of /api/dist. Why: one client keeps one state for the view. */
class Dist {
  das: Record<string, Da> = {};
  sources: DaSource[] = [];
  online = false;
  /** The Tap's `refused` from the last poll (TEST MODE off: no output goes on the wire), else null. Why: the face clears the key alarms when it is null. */
  refused: string | null = null;
  private listeners = new Set<() => void>();
  private shape = '';
  /** Polls while a view that watches shows (lazy: no polls while none shows). */
  private timer = new ShownTimer(1000, () => void this.poll());
  private busy = false;

  /** Adds a listener for a change of shape, and gives the function that removes it. */
  onChange(cb: () => void): () => void { this.listeners.add(cb); return () => this.listeners.delete(cb); }
  /** Calls each listener. */
  private emit(): void { this.listeners.forEach((cb) => cb()); }

  /** Polls while `el` (a view of this) is on the screen. More than one view can watch. */
  watch(el: Element): void { this.timer.watch(el); }

  /** Gets /api/dist once. With no answer, the state goes offline and empty. */
  async poll(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const d = await (await fetch(`${DAEMON}/api/dist`, { cache: 'no-store' })).json();
      this.das = d.das ?? {};
      this.sources = d.sources ?? [];
      this.refused = d.refused ?? null;
      this.online = true;
    } catch {
      if (this.online) { this.online = false; this.das = {}; this.sources = []; this.shape = ''; this.emit(); }
      return;
    } finally {
      this.busy = false;
    }
    const shape = JSON.stringify([this.das, this.sources.map((s) => [s.key, s.name, s.channels]), this.refused]);
    if (shape !== this.shape) { this.shape = shape; this.emit(); }
  }

  /** Gives DA `id`, or a fresh one. */
  of(id: string): Da { return this.das[id] ?? fresh(id); }

  /**
   * Sends a change and shows it at once. Gives null, or the reason when it cannot send.
   *
   * - `onRefused`: called with the reason when the Tap refuses the change with 409 (TEST MODE off). The next poll
   *   then gives back the state of the Tap.
   *
   * Why: each pick, key and name of the face goes through here.
   */
  set(id: string, change: Partial<Record<'from' | 'sap' | 'ravenna' | 'nmos' | 'out' | 'name' | 'on', unknown>>, onRefused?: (why: string) => void): string | null {
    if (!this.online) return 'no TAP';
    const d = (this.das[id] ??= fresh(id));
    if ('out' in change) {
      const o = d.outs[(change.out as number) - 1];
      if (o && 'on' in change) o.on = !!change.on;
      if (o && 'name' in change) { o.name = String(change.name) || `OUT ${o.out}`; o.named = !!change.name; }
    } else {
      Object.assign(d, change);
      if ('from' in change) d.from_name = this.sources.find((s) => s.key === change.from)?.name ?? '';
    }
    this.shape = '';
    this.emit();
    void fetch(`${DAEMON}/api/dist`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ id, ...change }) })
      .then(async (r) => {
        if (r.ok) { this.das[id] = await r.json(); return; }
        const why = refusedOf(r.status, await r.json().catch(() => null));
        if (why) { this.refused = why; onRefused?.(why); }
      })
      .catch(() => {})
      .finally(() => { this.shape = ''; void this.poll(); });
    return null;
  }
}

/** The one client of the DAs. */
export const dist = new Dist();
