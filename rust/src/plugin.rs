// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! DISTRIBUTION plugs in /api/dist and starts keeping its DAs' outputs on the wire (through Discovery's service).

use wbs_plugin::reply::loads_obj;
use wbs_plugin::{json_reply, Plugin, RouteResult};

struct Dist;

impl Plugin for Dist {
    fn name(&self) -> &'static str {
        "dist"
    }
    fn start(&self) {
        crate::start();
    }
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        (path == "/api/dist").then(|| Ok(json_reply(&crate::status())))
    }
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        (path == "/api/dist").then(|| loads_obj(body).and_then(|d| crate::control(&d)).map(|v| json_reply(&v)))
    }
}

/// Plug DISTRIBUTION into the host.
pub fn plug() {
    wbs_plugin::register(&Dist);
    wbs_plugin::params::declare(params());
}

/// The DISTRIBUTION rack's parameters, for the registry (wbs_plugin::params: IS-07, IS-12, the API card, LOGIC): each
/// DA of the rack (dist/<n>/…: its source, its SAP / RAVENNA / NMOS keys) and its eight outputs (dist/<n>/out/<k>/…).
pub fn params() -> Vec<wbs_plugin::params::Param> {
    use wbs_plugin::params::Param;
    const M: &str = "dist";
    const A: &str = "/api/dist";
    let mut v = Vec::new();
    for (i, id) in crate::RACK.iter().enumerate() {
        let (p, r) = (format!("dist/{}", i + 1), format!("/das/{id}"));
        let b = |k: &str| format!(r#"{{"id": "{id}", "{k}": $v}}"#);
        v.push(Param::text(M, format!("{p}/input"), format!("{id} · INPUT")).read(A, format!("{r}/from")).write(A, b("from")).on_air());
        for (k, w) in [("sap", "SAP"), ("ravenna", "RAVENNA"), ("nmos", "NMOS")] {
            v.push(Param::boolean(M, format!("{p}/{k}"), format!("{id} · {w}")).read(A, format!("{r}/{k}")).write(A, b(k)).on_air());
        }
        for k in 1..=crate::OUTS {
            let (op, ol, or) = (format!("{p}/out/{k}"), format!("{id} OUT {k}"), format!("{r}/outs/{}", k - 1));
            let ob = |key: &str| format!(r#"{{"id": "{id}", "out": {k}, "{key}": $v}}"#);
            v.push(Param::boolean(M, format!("{op}/on"), format!("{ol} · ON")).read(A, format!("{or}/on")).write(A, ob("on")).on_air());
            v.push(Param::text(M, format!("{op}/name"), format!("{ol} · NAME")).read(A, format!("{or}/name")).write(A, ob("name")));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_parameter_reads_a_value_and_its_body_parses() {
        let st = crate::status();
        for p in super::params() {
            let (_, ptr) = p.get.as_ref().unwrap();
            assert!(st.pointer(ptr).is_some(), "{} reads nothing at {ptr}", p.path);
            let probe = match &p.kind {
                wbs_plugin::params::Kind::Text => serde_json::json!(""),
                _ => serde_json::json!(0),
            };
            p.body(&probe).unwrap_or_else(|e| panic!("{e}"));
        }
    }
}
