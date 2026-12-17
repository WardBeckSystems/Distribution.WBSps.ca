// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The API of DISTRIBUTION: GET and POST /api/dist, the devices list (GET /api/plugins), and the test of the install
//! profile (`would_start`).
//!
//! Why a separate file: the API reads and changes the DAs, but the sync to Discovery and the disk are other jobs.
//! Used by: lib.rs (re-exports `status`, `devices`, `control`, `would_start`), plugin.rs.

use crate::store::save;
use crate::{clean_name, default_name, label, sources, state, sync, valid_id, wrap_id, Da, OUTS, OWNER, RACK};
use serde_json::{json, Map, Value};
use wbs_common::dry_run;
use wbs_plugin::services;
use wbs_sdp as sdp;

/// Tells if this POST /api/dist body puts something on the wire (an output switched on, or a source given to a DA).
/// A switch off, a name, and the SAP / RAVENNA / NMOS keys do not.
///
/// Why: a Tap that must not transmit refuses only the bodies that start something.
pub fn would_start(body: &Map<String, Value>) -> bool {
    body.get("on").and_then(Value::as_bool) == Some(true) || body.get("from").and_then(Value::as_str).is_some_and(|f| !f.trim().is_empty())
}

/// Gives the state of output `k` of DA `id`: its name, its switch, and what Discovery has on the wire for it.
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

/// Gives the state for GET /api/dist: each DA (the ten of the rack, then the others), the sources, and why the
/// outputs are refused.
///
/// Why: the DISTRIBUTION face draws from this answer.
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
        // The install profile: why no output can be on the wire now (the XTM shows the yellow dot alarm), or null.
        "refused": wbs_common::profile::refuse_test_signal(),
    })
}

/// Gives the DAs as devices of the plugin (GET /api/plugins): the ten of the rack, then the others kept. It reads only
/// the kept state (no source lookup, no Discovery call): the source of each DA, and its eight outputs.
///
/// Why: the Tap lists each device of each plugin, and the call must be fast.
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
                label: label(&id),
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

/// Does one POST /api/dist: the source and keys of a DA, or the name and switch of one output. Saves dist.json, syncs
/// Discovery and answers with the state of the DA.
///
/// Why: each pick, key and name of the DISTRIBUTION face comes here.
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
