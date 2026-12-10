/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The DISTRIBUTION rack's DAs, run by the Ward-Beck Audio Tap (this repo's rust/, /api/dist): one stream in,
 * eight outputs that are the same stream announced again under new SDPs (own name, own session).
 *
 * Polled once a second while the tab shows (nothing here meters). A change from here is shown at once and sent;
 * the reply is the TAP's word on that DA.
 */

import { ShownTimer } from '../../src/modules/visible-loop';

const DAEMON = 'http://localhost:8467';

export interface DaOut {
  out: number; name: string; named: boolean; on: boolean;
  on_sap: boolean; on_ravenna: boolean; on_nmos: boolean;
  double: string | null; error: string | null; sdp: string | null;
}
export interface Da {
  id: string; from: string; from_name: string; heard: boolean; protocol: string | null;
  multicast_ip: string | null; port: number | null; encoding: string | null; sample_rate: number | null; channels: number | null;
  sap: boolean; ravenna: boolean; nmos: boolean; error: string | null;
  outs: DaOut[];
}
export interface DaSource { key: string; name: string; protocol: string; multicast_ip: string | null; port: number | null; channels: number | null; sample_rate: number | null }

export const OUTS = 8;

/** A DA before the TAP has said anything: nothing in, eight outputs on, SAP. */
export const fresh = (id: string): Da => ({
  id, from: '', from_name: '', heard: false, protocol: null, multicast_ip: null, port: null, encoding: null, sample_rate: null, channels: null,
  sap: true, ravenna: false, nmos: false, error: null,
  outs: Array.from({ length: OUTS }, (_, k) => ({ out: k + 1, name: `OUT ${k + 1}`, named: false, on: true, on_sap: false, on_ravenna: false, on_nmos: false, double: null, error: null, sdp: null })),
});

class Dist {
  das: Record<string, Da> = {};
  sources: DaSource[] = [];
  online = false;
  private listeners = new Set<() => void>();
  private shape = '';
  /** while a view watching shows (lazy: nothing while none does) */
  private timer = new ShownTimer(1000, () => void this.poll());
  private busy = false;

  onChange(cb: () => void): () => void { this.listeners.add(cb); return () => this.listeners.delete(cb); }
  private emit(): void { this.listeners.forEach((cb) => cb()); }

  /** Poll while el (a view of this) is on screen; more than one view may watch */
  watch(el: Element): void { this.timer.watch(el); }

  async poll(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const d = await (await fetch(`${DAEMON}/api/dist`, { cache: 'no-store' })).json();
      this.das = d.das ?? {};
      this.sources = d.sources ?? [];
      this.online = true;
    } catch {
      if (this.online) { this.online = false; this.das = {}; this.sources = []; this.shape = ''; this.emit(); }
      return;
    } finally {
      this.busy = false;
    }
    const shape = JSON.stringify([this.das, this.sources.map((s) => [s.key, s.name, s.channels])]);
    if (shape !== this.shape) { this.shape = shape; this.emit(); }
  }

  of(id: string): Da { return this.das[id] ?? fresh(id); }

  /** Send a change; shown at once. Null, or why not. */
  set(id: string, change: Partial<Record<'from' | 'sap' | 'ravenna' | 'nmos' | 'out' | 'name' | 'on', unknown>>): string | null {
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
      .then(async (r) => { if (r.ok) this.das[id] = await r.json(); })
      .catch(() => {})
      .finally(() => { this.shape = ''; void this.poll(); });
    return null;
  }
}

export const dist = new Dist();
