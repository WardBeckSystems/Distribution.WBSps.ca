// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! DISTRIBUTION plugs in /api/dist and starts keeping its DAs' outputs on the wire (through Discovery's service).

use wbs_plugin::reply::{loads_obj, refused};
use wbs_plugin::{json_reply, Plugin, RouteResult};

struct Dist;

impl Plugin for Dist {
    wbs_plugin::endpoints!();
    fn name(&self) -> &'static str {
        "dist"
    }
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::devices()
    }
    fn start(&self) {
        // the profile switches transmit: the outputs are withdrawn at once, or announced again as left
        wbs_common::profile::on_change(|old, new| {
            if old.transmit != new.transmit {
                crate::resync();
            }
        });
        crate::start();
    }
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        (path == "/api/dist").then(|| Ok(json_reply(&crate::status())))
    }
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        (path == "/api/dist").then(|| {
            let d = loads_obj(body)?;
            if let Some(why) = wbs_common::profile::refuse_transmit().filter(|_| crate::would_start(&d)) {
                return Ok(refused(&why));
            }
            crate::control(&d).map(|v| json_reply(&v))
        })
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
    use wbs_common::profile::{self, Profile};
    use wbs_plugin::{Plugin, Reply};

    #[test]
    fn devices_list_the_rack() {
        let d = super::Dist.devices();
        let ids: Vec<&str> = d.iter().take(crate::RACK.len()).map(|d| d.id.as_str()).collect();
        assert_eq!(ids, crate::RACK);
        assert_eq!(d[1].kind, "distribution-amp");
        let outs = d[1].extra["outs"].as_array().unwrap();
        assert_eq!(outs.len(), crate::OUTS);
        assert_eq!(outs[2]["id"], "DA.2/3");
    }

    #[test]
    fn listen_refuses_an_output_on_but_not_off() {
        profile::set_unsaved(Profile::Listen);
        let st = |r: Option<wbs_plugin::RouteResult>| match r {
            Some(Ok(Reply::Json(s, _))) => s,
            Some(Ok(_)) => 200,
            Some(Err(e)) => panic!("{e}"),
            None => 404,
        };
        assert_eq!(st(super::Dist.post("/api/dist", r#"{"id": "DA", "out": 1, "on": true}"#)), 409);
        assert_eq!(st(super::Dist.post("/api/dist", r#"{"id": "DA", "out": 1, "on": false}"#)), 200);
        assert_eq!(crate::status()["das"]["DA"]["outs"][0]["on"], false, "the stop went through");
        assert!(crate::status()["refused"].as_str().unwrap().contains("listen"));
        profile::set_unsaved(Profile::Full);
    }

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
