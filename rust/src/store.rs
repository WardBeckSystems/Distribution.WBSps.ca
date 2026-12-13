// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The saved DAs: dist.json next to the log of the Tap (WBS_DIST_FILE for another path).
//!
//! Why a separate file: the disk is one job. Used by: lib.rs (`state` loads the file), api.rs (`save` after each
//! POST).

use crate::{valid_id, Da, OUTS};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Gives the path of dist.json: WBS_DIST_FILE, else next to the log of the Tap.
fn save_path() -> std::path::PathBuf {
    std::env::var("WBS_DIST_FILE").map(Into::into).unwrap_or_else(|_| wbs_log::log_path().with_file_name("dist.json"))
}

/// Reads dist.json. The first time, it takes the DAs from "dist" in discovery.json, where Discovery kept them while
/// this was part of it.
///
/// Why: the DAs of a Tap from before the move must not be lost.
pub(crate) fn load_file() -> BTreeMap<String, Da> {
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

/// Writes the DAs to dist.json (not in tests). A failure goes to the log.
pub(crate) fn save(das: &BTreeMap<String, Da>) {
    if cfg!(test) {
        return;
    }
    if let Err(e) = std::fs::write(save_path(), serde_json::to_string_pretty(&save_json(das)).unwrap_or_default()) {
        wbs_log::warn("DISTRIBUTION", &format!("save {}: {e}", save_path().display()));
    }
}

/// Reads the DAs from saved JSON. It skips an id that is not a DA id. Why: `load_file` and the tests use it.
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

/// Gives the DAs as saved JSON. Why: `save` writes it, and the test reads it back.
pub fn save_json(das: &BTreeMap<String, Da>) -> Value {
    Value::Object(
        das.iter()
            .map(|(id, d)| (id.clone(), json!({"from": d.from, "from_name": d.from_name, "sap": d.sap, "ravenna": d.ravenna, "nmos": d.nmos, "names": d.names, "on": d.on})))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_and_loaded() {
        let mut m = BTreeMap::new();
        let mut d = Da { from: "sap:x".into(), from_name: "X".into(), ravenna: true, ..Da::default() };
        d.names[2] = "STUDIO C".into();
        d.on[7] = false;
        m.insert("DA.4".to_string(), d);
        assert_eq!(load(&save_json(&m)), m);
    }
}
