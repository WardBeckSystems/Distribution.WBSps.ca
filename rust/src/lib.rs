// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! DISTRIBUTION (the XTM's DISTRIBUTION tab): distribution amplifiers for streams. A DA takes one stream, any width
//! (1 … 64 channels: a SAP or RAVENNA stream heard on the network, or one of this Tap's own transmitters), and makes
//! eight outputs of it (user, 2026-12-04: "takes in a single n channel wide stream and makes n copies … so 8 outs …
//! with new names … they are really the same stream … but with new SDPs over top of them").
//!
//! So no audio is copied: each output is the source's SDP announced again (Discovery's wrapped pseudo devices, through its service:
//! put_owned / owned, owner "dist"),
//! the same c= group and m= port, with
//!   s=  the output's own name (default "<source> <n>"; named by the user)
//!   o=  its own session id, so a receiver sees eight sessions, not one
//!   i=  the source's i=, then "Distributed by DA.2 OUT 3 from <source>"
//! on SAP and / or RAVENNA and / or NMOS (the DA's three keys). An output is never a "double" of its own source (that
//! is the point); a RAVENNA name taken by someone else still is. When the source's SDP changes, its outputs are
//! announced again; when the source is gone, they are withdrawn.
//!
//! GET  /api/dist                 {das: {DA: {…, outs: [8]}}, sources: [...], outs: 8}
//! POST /api/dist {id, from?: <source key> | "", sap?, ravenna?, nmos?}
//!                {id, out: 1…8, name?: text ("" = the default), on?: bool}
//! Ids are DA, DA.2 … DA.99 (the rack: DA … DA.10). Kept in dist.json beside the log (once taken over from
//! discovery.json's "dist", where they were kept while this was part of Discovery).
//!
//! The face is this repo's web/ (the XTM's DISTRIBUTION tab); this crate is its Audio Tap plugin, built in the Tap's
//! workspace (modules/Distribution.WBSps.ca/rust).


pub mod plugin;
pub use plugin::plug;

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use wbs_common::dry_run;
use wbs_plugin::services;
use wbs_sdp as sdp;

/// The owner Discovery knows the DAs' outputs by.
const OWNER: &str = "dist";

/// Outputs per DA.
pub const OUTS: usize = 8;
/// The DISTRIBUTION rack: ten DAs.
pub const RACK: [&str; 10] = ["DA", "DA.2", "DA.3", "DA.4", "DA.5", "DA.6", "DA.7", "DA.8", "DA.9", "DA.10"];

#[derive(Clone, Debug, PartialEq)]
pub struct Da {
    /// a wild key ("sap:…", "ravenna:…") or "mine:<flow id>"; "" nothing
    pub from: String,
    /// the source's name when last heard (shown while it is gone)
    pub from_name: String,
    pub sap: bool,
    pub ravenna: bool,
    pub nmos: bool,
    /// each output's own name ("" = the default)
    pub names: [String; OUTS],
    pub on: [bool; OUTS],
    pub error: Option<String>,
}

impl Default for Da {
    fn default() -> Da {
        Da { from: String::new(), from_name: String::new(), sap: true, ravenna: false, nmos: false, names: Default::default(), on: [true; OUTS], error: None }
    }
}

fn state() -> MutexGuard<'static, BTreeMap<String, Da>> {
    static S: OnceLock<Mutex<BTreeMap<String, Da>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(load_file())).lock().unwrap_or_else(|e| e.into_inner())
}

/// DA, DA.2 … DA.99.
pub fn valid_id(id: &str) -> bool {
    let mut p = id.split('.');
    p.next() == Some("DA") && p.next().is_none_or(|n| n.parse::<u32>().is_ok_and(|n| (2..100).contains(&n))) && p.next().is_none()
}

/// The wrapped stream an output is: "DA.2/3".
pub fn wrap_id(id: &str, k: usize) -> String {
    format!("{id}/{}", k + 1)
}

/// An output's default name.
pub fn default_name(src: &str, k: usize) -> String {
    format!("{} {}", if src.is_empty() { "OUT" } else { src }, k + 1)
}

fn clean_name(raw: &str) -> Option<String> {
    let n: String = raw.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(64).collect();
    (!n.is_empty()).then_some(n)
}

/// What a DA can take: (key, name, protocol, SDP).
#[derive(Clone)]
pub struct Source {
    pub key: String,
    pub name: String,
    pub protocol: String,
    pub sdp: String,
}

/// Every stream a DA can take: the network's (with an SDP, by name, from Discovery), then this Tap's own transmitters.
pub fn sources() -> Vec<Source> {
    let mut v: Vec<Source> = services::discovery()
        .sources()
        .iter()
        .filter_map(|w| {
            Some(Source { key: w["key"].as_str()?.to_string(), name: w["name"].as_str().unwrap_or_default().to_string(), protocol: w["protocol"].as_str().unwrap_or_default().to_string(), sdp: w["sdp"].as_str()?.to_string() })
        })
        .collect();
    let st = services::aes67().status();
    if let Some(a) = st["transmitters"].as_array() {
        v.extend(a.iter().filter_map(|t| {
            Some(Source {
                key: format!("mine:{}", t["flow_id"].as_str()?),
                name: t["name"].as_str().unwrap_or_default().to_string(),
                protocol: "mine".into(),
                sdp: t["sdp"].as_str().filter(|s| !s.is_empty())?.to_string(),
            })
        }));
    }
    v
}

/// The source's SDP over again, as output `k` of DA `id`: its own session id, the distribution in i=, then named.
pub fn copy_sdp(src: &str, src_name: &str, id: &str, k: usize, name: &str) -> String {
    let h = sdp::homogenize(src);
    let sess = sdp::fnv(&format!("{}:{}", sdp::host_name(), wrap_id(id, k)));
    let first_m = h.lines().position(|l| l.starts_with("m=")).unwrap_or(usize::MAX);
    let tag = format!("Distributed by {id} OUT {} from {src_name}", k + 1);
    let mut had_i = false;
    let mut out: Vec<String> = h
        .lines()
        .enumerate()
        .map(|(n, l)| {
            if let Some(o) = l.strip_prefix("o=") {
                let mut p: Vec<&str> = o.split(' ').collect();
                let s = sess.to_string();
                if p.len() >= 2 {
                    p[1] = &s;
                }
                format!("o={}", p.join(" "))
            } else if l.starts_with("i=") && n < first_m && !had_i {
                had_i = true;
                format!("{l} · {tag}")
            } else {
                l.to_string()
            }
        })
        .collect();
    if !had_i {
        out.push(format!("i={tag}")); // homogenize puts it after s=, before the media
        let m = out.iter().position(|l| l.starts_with("m=")).unwrap_or(out.len());
        let i = out.pop().unwrap();
        out.insert(m, i);
    }
    add_path_step(&mut out, src_name, &tag);
    sdp::rename(&out.join("\r\n"), name)
}

/// The signal path (a=x-wbs-path / a=x-wbs-step, as the Tap's transmitters write it) carried on with the DA: the
/// source's path, then this copy. A source without one (heard on the network) starts the path where it was received.
fn add_path_step(out: &mut Vec<String>, src_name: &str, tag: &str) {
    let first_m = out.iter().position(|l| l.starts_with("m=")).unwrap_or(out.len());
    let mut steps: Vec<String> = Vec::new();
    match out[..first_m].iter().position(|l| l.starts_with("a=x-wbs-path:")) {
        Some(p) => out[p].push_str(&format!(" → {tag}")),
        None => {
            let group = out.iter().find_map(|l| l.strip_prefix("c=IN IP4 ")).map(|c| c.split('/').next().unwrap_or(c).to_string()).unwrap_or_default();
            let port = out.iter().find_map(|l| l.strip_prefix("m=audio ")).and_then(|m| m.split(' ').next()).unwrap_or("").to_string();
            let rx = format!("Received: AES67 stream \"{src_name}\" at {group}:{port}");
            out.insert(first_m, format!("a=x-wbs-path:{rx} → {tag}"));
            steps.push(rx);
        }
    }
    steps.push(tag.to_string());
    let first_m = out.iter().position(|l| l.starts_with("m=")).unwrap_or(out.len());
    let last = out[..first_m].iter().rposition(|l| l.starts_with("a=x-wbs-step:") || l.starts_with("a=x-wbs-path:")).unwrap_or(first_m);
    let n = out[..first_m].iter().filter(|l| l.starts_with("a=x-wbs-step:")).count();
    for (k, st) in steps.into_iter().enumerate() {
        out.insert(last + 1 + k, format!("a=x-wbs-step:{} {st}", n + k + 1));
    }
}

/// The DAs' outputs as Discovery should announce them, and each DA's error: given what can be heard now.
fn wanted(das: &mut BTreeMap<String, Da>, srcs: &[Source]) -> Vec<Value> {
    let mut outs = Vec::new();
    for (id, da) in das.iter_mut() {
        let src = srcs.iter().find(|s| !da.from.is_empty() && s.key == da.from);
        da.error = match src {
            None if !da.from.is_empty() => Some(format!("{} is not heard", if da.from_name.is_empty() { &da.from } else { &da.from_name })),
            _ => None,
        };
        let Some(s) = src else { continue };
        if s.name != da.from_name {
            da.from_name = s.name.clone();
        }
        for k in (0..OUTS).filter(|&k| da.on[k]) {
            let name = if da.names[k].is_empty() { default_name(&s.name, k) } else { da.names[k].clone() };
            outs.push(json!({
                "id": wrap_id(id, k), "name": name, "from": da.from, "src": s.name,
                "sdp": copy_sdp(&s.sdp, &s.name, id, k, &name),
                "sap": da.sap, "ravenna": da.ravenna, "nmos": da.nmos,
            }));
        }
    }
    outs
}

/// Hand Discovery the outputs as they should be now (made, renamed, re-announced, withdrawn there).
fn sync() {
    // the sources are only looked up for a DA that takes one (the lookup is most of the cost: every transmitter's SDP)
    let any = state().values().any(|d| !d.from.is_empty());
    let srcs = if any { sources() } else { Vec::new() };
    let mut outs = {
        let mut das = state();
        wanted(&mut das, &srcs)
    };
    // the install profile: a Tap that may not transmit announces no output (kept as left, back when it may again)
    if wbs_common::profile::refuse_transmit().is_some() {
        outs.clear();
    }
    services::discovery().put_owned(OWNER, outs);
}

/// Would this POST /api/dist body put something on the wire? (An output switched on, or a DA given a source.)
/// Switching off, renaming and the SAP / RAVENNA / NMOS keys do not.
pub fn would_start(body: &Map<String, Value>) -> bool {
    body.get("on").and_then(Value::as_bool) == Some(true) || body.get("from").and_then(Value::as_str).is_some_and(|f| !f.trim().is_empty())
}

/// Hand Discovery what may be on the wire now (the profile changed).
pub fn resync() {
    sync();
}

fn out_json(on_wire: &Value, id: &str, da: &Da, k: usize) -> Value {
    let w = &on_wire[wrap_id(id, k)];
    let has = w.is_object();
    json!({
        "out": k + 1,
        "name": if has { w["name"].clone() } else { Value::from(if da.names[k].is_empty() { default_name(&da.from_name, k) } else { da.names[k].clone() }) },
        "named": !da.names[k].is_empty(),
        "on": da.on[k],
        "on_sap": has && w["on_sap"].as_bool().unwrap_or(false),
        "on_ravenna": has && w["on_ravenna"].as_bool().unwrap_or(false),
        "on_nmos": has && w["on_nmos"].as_bool().unwrap_or(false),
        "double": if has { w["double"].clone() } else { Value::Null },
        "error": if has { w["error"].clone() } else { Value::Null },
        "sdp": if has { w["sdp"].clone() } else { Value::Null },
    })
}

/// GET /api/dist
pub fn status() -> Value {
    let srcs = sources();
    let on_wire = services::discovery().owned(OWNER);
    let st = state();
    let mut das = Map::new();
    let fresh = Da::default();
    let mut ids: Vec<String> = RACK.iter().map(|s| s.to_string()).collect();
    ids.extend(st.keys().filter(|k| !RACK.contains(&k.as_str())).cloned());
    for id in ids {
        let da = st.get(&id).unwrap_or(&fresh);
        let src = srcs.iter().find(|s| !da.from.is_empty() && s.key == da.from);
        let f = src.map(|s| sdp::facts(&s.sdp)).unwrap_or_default();
        das.insert(
            id.clone(),
            json!({
                "id": id, "from": da.from, "from_name": da.from_name, "heard": src.is_some(),
                "protocol": src.map(|s| s.protocol.clone()),
                "multicast_ip": f.group, "port": f.port, "encoding": f.encoding, "sample_rate": f.sample_rate, "channels": f.channels,
                "sap": da.sap, "ravenna": da.ravenna, "nmos": da.nmos, "error": da.error,
                "outs": (0..OUTS).map(|k| out_json(&on_wire, &id, da, k)).collect::<Vec<_>>(),
            }),
        );
    }
    json!({
        "das": das,
        "outs": OUTS,
        "sources": srcs.iter().map(|s| {
            let f = sdp::facts(&s.sdp);
            json!({"key": s.key, "name": s.name, "protocol": s.protocol, "multicast_ip": f.group, "port": f.port, "channels": f.channels, "sample_rate": f.sample_rate})
        }).collect::<Vec<_>>(),
        "dry_run": dry_run(),
        // the install profile: why no output may be on the wire now (the XTM shows the yellow dot alarm), or null
        "refused": wbs_common::profile::refuse_transmit(),
    })
}

/// The DAs as devices of the plugin (GET /api/plugins): the rack's ten, then any other kept. Read from the kept
/// state only (no source lookup, no Discovery call): what each takes, and its eight outputs.
pub fn devices() -> Vec<wbs_plugin::Device> {
    let st = state();
    let fresh = Da::default();
    let mut ids: Vec<String> = RACK.iter().map(|s| s.to_string()).collect();
    ids.extend(st.keys().filter(|k| !RACK.contains(&k.as_str())).cloned());
    ids.into_iter()
        .map(|id| {
            let da = st.get(&id).unwrap_or(&fresh);
            let outs: Vec<Value> = (0..OUTS)
                .map(|k| {
                    let name = if da.names[k].is_empty() { default_name(&da.from_name, k) } else { da.names[k].clone() };
                    json!({"out": k + 1, "id": wrap_id(&id, k), "name": name, "on": da.on[k]})
                })
                .collect();
            wbs_plugin::Device {
                label: id.clone(),
                kind: "distribution-amp".into(),
                on: !da.from.is_empty() && da.error.is_none(),
                reads: if da.from.is_empty() { Vec::new() } else { vec![da.from.clone()] },
                endpoints: vec![format!("/api/dist#{id}")],
                extra: json!({
                    "from_name": da.from_name, "sap": da.sap, "ravenna": da.ravenna, "nmos": da.nmos,
                    "error": da.error, "outs": outs,
                }),
                id,
                ..Default::default()
            }
        })
        .collect()
}

/// POST /api/dist
pub fn control(body: &Map<String, Value>) -> Result<Value, String> {
    let id = body.get("id").and_then(Value::as_str).ok_or("id is missing")?.to_string();
    if !valid_id(&id) {
        return Err(format!("no DA '{id}' (DA, DA.2 … DA.99)"));
    }
    let b = |k: &str| body.get(k).and_then(Value::as_bool);
    let srcs = sources();
    {
        let mut st = state();
        let mut da = st.get(&id).cloned().unwrap_or_default();
        if let Some(f) = body.get("from") {
            let f = f.as_str().unwrap_or_default().trim().to_string();
            if !f.is_empty() {
                da.from_name = srcs.iter().find(|s| s.key == f).ok_or_else(|| format!("no stream {f}"))?.name.clone();
            } else {
                da.from_name.clear();
            }
            da.from = f;
        }
        for (k, v) in [("sap", &mut da.sap), ("ravenna", &mut da.ravenna), ("nmos", &mut da.nmos)] {
            if let Some(x) = b(k) {
                *v = x;
            }
        }
        if let Some(o) = body.get("out") {
            let k = o.as_u64().filter(|k| (1..=OUTS as u64).contains(k)).ok_or(format!("out must be 1 … {OUTS}"))? as usize - 1;
            if let Some(n) = body.get("name") {
                da.names[k] = n.as_str().and_then(clean_name).unwrap_or_default();
            }
            if let Some(on) = b("on") {
                da.on[k] = on;
            }
        }
        st.insert(id.clone(), da);
        save(&st);
    }
    sync();
    Ok(status()["das"][&id].clone())
}

// ---- kept ----

fn save_path() -> std::path::PathBuf {
    std::env::var("WBS_DIST_FILE").map(Into::into).unwrap_or_else(|_| wbs_log::log_path().with_file_name("dist.json"))
}

/// dist.json; the first time, the DAs Discovery kept in discovery.json ("dist") while this was part of it.
fn load_file() -> BTreeMap<String, Da> {
    if let Ok(t) = std::fs::read_to_string(save_path()) {
        return serde_json::from_str::<Value>(&t).map(|v| load(&v)).unwrap_or_default();
    }
    let old = std::env::var("WBS_DISCOVERY_FILE").map(Into::into).unwrap_or_else(|_| wbs_log::log_path().with_file_name("discovery.json"));
    let das = std::fs::read_to_string(old).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|v| load(&v["dist"])).unwrap_or_default();
    if !das.is_empty() && !cfg!(test) {
        save(&das);
        wbs_log::info("DISTRIBUTION", &format!("{} DAs taken over from discovery.json", das.len()));
    }
    das
}

fn save(das: &BTreeMap<String, Da>) {
    if cfg!(test) {
        return;
    }
    if let Err(e) = std::fs::write(save_path(), serde_json::to_string_pretty(&save_json(das)).unwrap_or_default()) {
        wbs_log::warn("DISTRIBUTION", &format!("save {}: {e}", save_path().display()));
    }
}

/// The DAs as saved.
pub fn load(v: &Value) -> BTreeMap<String, Da> {
    let mut m = BTreeMap::new();
    let Some(o) = v.as_object() else { return m };
    for (id, d) in o {
        if !valid_id(id) {
            continue;
        }
        let s = |k: &str| d[k].as_str().unwrap_or_default().to_string();
        let mut da = Da { from: s("from"), from_name: s("from_name"), sap: d["sap"].as_bool().unwrap_or(true), ravenna: d["ravenna"].as_bool().unwrap_or(false), nmos: d["nmos"].as_bool().unwrap_or(false), ..Da::default() };
        for k in 0..OUTS {
            da.names[k] = d["names"][k].as_str().unwrap_or_default().to_string();
            da.on[k] = d["on"][k].as_bool().unwrap_or(true);
        }
        m.insert(id.clone(), da);
    }
    m
}

pub fn save_json(das: &BTreeMap<String, Da>) -> Value {
    Value::Object(
        das.iter()
            .map(|(id, d)| (id.clone(), json!({"from": d.from, "from_name": d.from_name, "sap": d.sap, "ravenna": d.ravenna, "nmos": d.nmos, "names": d.names, "on": d.on})))
            .collect(),
    )
}

/// The outputs follow their sources: every second, what Discovery should announce (Discovery waits out its SAP
/// start-up itself before anything goes on the wire).
pub fn start() {
    std::thread::spawn(|| {
        let mut ago = u32::MAX;
        while !wbs_common::is_shutting_down() {
            std::thread::sleep(Duration::from_secs(1));
            // asleep (wbs_common::demand): what is on the wire is kept; looked over every 30 s, not every second
            ago = ago.saturating_add(1);
            if wbs_common::demand::awake() || ago >= 30 {
                ago = 0;
                sync();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "v=0\r\no=- 1234 7 IN IP4 10.0.0.9\r\ns=32ME STREAM\r\ni=Source: desk\r\nc=IN IP4 239.1.1.1/32\r\nt=0 0\r\nm=audio 5004 RTP/AVP 97\r\ni=media info\r\na=rtpmap:97 L24/48000/8\r\n";
    #[test]
    fn starts_are_told_from_stops() {
        let m = |s: &str| serde_json::from_str::<Map<String, Value>>(s).unwrap();
        assert!(would_start(&m(r#"{"id": "DA", "out": 1, "on": true}"#)));
        assert!(would_start(&m(r#"{"id": "DA", "from": "sap:1"}"#)));
        assert!(!would_start(&m(r#"{"id": "DA", "out": 1, "on": false}"#)));
        assert!(!would_start(&m(r#"{"id": "DA", "from": ""}"#)));
        assert!(!would_start(&m(r#"{"id": "DA", "out": 2, "name": "X"}"#)));
        assert!(!would_start(&m(r#"{"id": "DA", "sap": true}"#)));
    }

    #[test]
    fn ids() {
        assert!(valid_id("DA") && valid_id("DA.10") && valid_id("DA.99"));
        assert!(!valid_id("DA.1") && !valid_id("DB") && !valid_id("DA.2.3") && !valid_id("DA.100"));
        assert_eq!(wrap_id("DA.2", 2), "DA.2/3");
        assert_eq!(default_name("32ME STREAM", 0), "32ME STREAM 1");
    }

    #[test]
    fn same_stream_new_sdp() {
        let a = copy_sdp(SRC, "32ME STREAM", "DA", 0, "STUDIO A");
        let b = copy_sdp(SRC, "32ME STREAM", "DA", 1, "STUDIO B");
        // the same stream
        for c in [&a, &b] {
            let f = sdp::facts(c);
            assert_eq!((f.group.as_deref(), f.port, f.channels), (Some("239.1.1.1"), Some(5004), Some(8)));
        }
        // its own name, its own session, the distribution said in the session i= (the media i= untouched)
        assert_eq!(sdp::field(&a, "s"), Some("STUDIO A"));
        assert_ne!(sdp::field(&a, "o"), sdp::field(SRC, "o"));
        assert_ne!(sdp::field(&a, "o"), sdp::field(&b, "o"));
        assert!(sdp::field(&a, "o").unwrap().ends_with(" 7 IN IP4 10.0.0.9"));
        assert_eq!(sdp::field(&a, "i"), Some("Source: desk · Distributed by DA OUT 1 from 32ME STREAM"));
        assert!(a.contains("i=media info"));
        // no session i= in the source: one is made, before the media
        let bare = SRC.replace("i=Source: desk\r\n", "");
        let c = copy_sdp(&bare, "32ME STREAM", "DA.3", 7, "X");
        assert_eq!(sdp::field(&c, "i"), Some("Distributed by DA.3 OUT 8 from 32ME STREAM"));
        assert!(c.find("i=Distributed").unwrap() < c.find("m=").unwrap());
        // the path: a wild source starts where it was received, then the copy
        assert!(a.contains("a=x-wbs-path:Received: AES67 stream \"32ME STREAM\" at 239.1.1.1:5004 → Distributed by DA OUT 1"), "{a}");
        assert!(a.contains("a=x-wbs-step:1 Received: AES67 stream \"32ME STREAM\" at 239.1.1.1:5004\r\na=x-wbs-step:2 Distributed by DA OUT 1"), "{a}");
        // a source with a path: carried on
        let pathed = SRC.replace("t=0 0\r\n", "t=0 0\r\na=x-wbs-path:Tone → Sent\r\na=x-wbs-step:1 Tone\r\na=x-wbs-step:2 Sent\r\n");
        let d = copy_sdp(&pathed, "32ME STREAM", "DA.2", 2, "Out");
        assert!(d.contains("a=x-wbs-path:Tone → Sent → Distributed by DA.2 OUT 3"), "{d}");
        assert!(d.contains("a=x-wbs-step:2 Sent\r\na=x-wbs-step:3 Distributed by DA.2 OUT 3"), "{d}");
    }

    #[test]
    fn saved_and_loaded() {
        let mut m = BTreeMap::new();
        let mut d = Da { from: "sap:x".into(), from_name: "X".into(), ravenna: true, ..Da::default() };
        d.names[2] = "STUDIO C".into();
        d.on[7] = false;
        m.insert("DA.4".to_string(), d);
        assert_eq!(load(&save_json(&m)), m);
    }

    #[test]
    fn outputs_wanted() {
        let mut m = BTreeMap::new();
        let mut d = Da { from: "sap:x".into(), ..Da::default() };
        d.on[1] = false;
        d.names[2] = "STUDIO C".into();
        m.insert("DA.2".to_string(), d);
        m.insert("DA.3".to_string(), Da { from: "sap:gone".into(), from_name: "GONE".into(), ..Da::default() });
        let srcs = [Source { key: "sap:x".into(), name: "32ME STREAM".into(), protocol: "sap".into(), sdp: SRC.into() }];
        let outs = wanted(&mut m, &srcs);
        assert_eq!(outs.len(), OUTS - 1);
        assert_eq!(outs[0]["id"], "DA.2/1");
        assert_eq!(outs[0]["name"], "32ME STREAM 1");
        assert_eq!(outs[1]["id"], "DA.2/3");
        assert_eq!(outs[1]["name"], "STUDIO C");
        assert_eq!(sdp::field(outs[1]["sdp"].as_str().unwrap(), "s"), Some("STUDIO C"));
        assert_eq!(m["DA.3"].error.as_deref(), Some("GONE is not heard"));
        assert_eq!(m["DA.2"].error, None);
    }
}
