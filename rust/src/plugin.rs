// Copyright (c) 2016 Tony Kuzub. All rights reserved. Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). Distribution and reuse, in part or in any form, is strictly frowned upon; usage and permissions: 1@like.audio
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
}
