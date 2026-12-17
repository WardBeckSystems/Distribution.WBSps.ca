// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Plugs DISTRIBUTION into the Tap: /api/dist, the devices and the parameters. At the start, it keeps the outputs of
//! the DAs on the wire (through the service of Discovery).
//!
//! Why a separate file: the plugin contract of the Tap (`wbs_plugin`) is one job. Used by: lib.rs (`plug`).

use wbs_plugin::reply::{loads_obj, refused};
use wbs_plugin::{json_reply, Plugin, RouteResult};

/// The DISTRIBUTION plugin. Why: the Tap host routes /api/dist to it.
struct Dist;

/// The routes, devices and start of DISTRIBUTION. Why: the Tap host calls these.
impl Plugin for Dist {
    wbs_plugin::endpoints!();
    /// The plugin name: "dist".
    fn name(&self) -> &'static str {
        "dist"
    }
    /// The DAs. Why: GET /api/plugins lists them.
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::devices()
    }
    /// Starts the sync, and follows the install profile.
    fn start(&self) {
        // The profile switches transmit, or the user switches TEST MODE: the outputs are withdrawn at once, or
        // announced again as they were.
        wbs_common::profile::on_change(|old, new| {
            if old.test_signal() != new.test_signal() {
                crate::resync();
            }
        });
        crate::start();
    }
    /// Answers GET /api/dist.
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        (path == "/api/dist").then(|| Ok(json_reply(&crate::status())))
    }
    /// Answers POST /api/dist. A Tap that must not transmit, or with TEST MODE off, refuses a body that starts an
    /// output.
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        (path == "/api/dist").then(|| {
            let d = loads_obj(body)?;
            if let Some(why) = wbs_common::profile::refuse_test_signal().filter(|_| crate::would_start(&d)) {
                return Ok(refused(&why));
            }
            crate::control(&d).map(|v| json_reply(&v))
        })
    }
}

/// Plugs DISTRIBUTION into the host. Why: the Tap calls each plugin at the start.
pub fn plug() {
    wbs_plugin::register(&Dist);
    wbs_plugin::params::declare(params());
}

/// Gives the parameters of the DISTRIBUTION rack for the registry (wbs_plugin::params): each DA of the rack
/// (dist/<n>/…: its source, its SAP / RAVENNA / NMOS keys) and its eight outputs (dist/<n>/out/<k>/…).
///
/// Why: IS-07, IS-12, the API card and LOGIC read and set the DAs through these parameters.
pub fn params() -> Vec<wbs_plugin::params::Param> {
    use wbs_plugin::params::Param;
    const M: &str = "dist";
    const A: &str = "/api/dist";
    let mut v = Vec::new();
    for (i, id) in crate::RACK.iter().enumerate() {
        let (p, r, m) = (format!("dist/{}", i + 1), format!("/das/{id}"), crate::label(id));
        let b = |k: &str| format!(r#"{{"id": "{id}", "{k}": $v}}"#);
        v.push(Param::text(M, format!("{p}/input"), format!("{m} · INPUT")).read(A, format!("{r}/from")).write(A, b("from")).on_air());
        for (k, w) in [("sap", "SAP"), ("ravenna", "RAVENNA"), ("nmos", "NMOS")] {
            v.push(Param::boolean(M, format!("{p}/{k}"), format!("{m} · {w}")).read(A, format!("{r}/{k}")).write(A, b(k)).on_air());
        }
        for k in 1..=crate::OUTS {
            let (op, ol, or) = (format!("{p}/out/{k}"), format!("{m} OUT {k}"), format!("{r}/outs/{}", k - 1));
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
        assert_eq!(d[1].label, "M605N.2", "the label follows the face, the id stays");
        assert_eq!(d[1].kind, "distribution-amp");
        let outs = d[1].extra["outs"].as_array().unwrap();
        assert_eq!(outs.len(), crate::OUTS);
        assert_eq!(outs[2]["id"], "DA.2/3");
    }

    #[test]
    fn listen_refuses_an_output_on_but_not_off() {
        let _g = profile::serial();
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

    /// Checks that TEST MODE off refuses an output on in a full profile, with the reason of the yellow dot alarm.
    /// Why: Tap #10, the DA outputs are test transmitters.
    #[test]
    fn test_mode_off_refuses_an_output_on() {
        let _g = profile::serial();
        profile::set_unsaved(Profile::Full);
        profile::set_test_mode_unsaved(false);
        match super::Dist.post("/api/dist", r#"{"id": "DA", "out": 1, "on": true}"#) {
            Some(Ok(Reply::Json(409, b))) => assert!(String::from_utf8_lossy(&b).contains(profile::TEST_MODE_OFF)),
            _ => panic!("409 expected"),
        }
        assert_eq!(crate::status()["refused"], profile::TEST_MODE_OFF);
        profile::set_test_mode_unsaved(true);
        assert!(crate::status()["refused"].is_null());
        profile::set_test_mode_unsaved(false);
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
