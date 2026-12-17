// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The SDP of each output of a DA: the SDP of the source again, with its own session id, its name, the distribution
//! in i=, and the signal path carried on.
//!
//! Why a separate file: the SDP text is pure, with no state or network. The tests check it alone. Used by: lib.rs
//! (`wanted`).

use crate::{label, wrap_id};
use wbs_sdp as sdp;

/// Gives the SDP of the source again, as output `k` of DA `id`: its own session id, the distribution in i=, and the
/// name `name`.
///
/// Why: a receiver must see eight sessions with their own names, all on the same stream.
///
/// ```
/// let src = "v=0\r\no=- 1 1 IN IP4 192.0.2.1\r\ns=DESK\r\nc=IN IP4 239.0.0.1/32\r\nt=0 0\r\n\
///            m=audio 5004 RTP/AVP 97\r\na=rtpmap:97 L24/48000/2\r\n";
/// // Outputs 1 and 2 of the first DA: the same multicast, two names, two sessions.
/// let a = wbs_dist::copy_sdp(src, "DESK", "DA", 0, "STUDIO A");
/// let b = wbs_dist::copy_sdp(src, "DESK", "DA", 1, "STUDIO B");
/// assert!(a.contains("s=STUDIO A") && b.contains("s=STUDIO B"));
/// assert!(a.contains("239.0.0.1") && b.contains("239.0.0.1"));
/// assert_ne!(a.lines().find(|l| l.starts_with("o=")), b.lines().find(|l| l.starts_with("o=")));
/// ```
pub fn copy_sdp(src: &str, src_name: &str, id: &str, k: usize, name: &str) -> String {
    let h = sdp::homogenize(src);
    let sess = sdp::fnv(&format!("{}:{}", sdp::host_name(), wrap_id(id, k)));
    let first_m = h.lines().position(|l| l.starts_with("m=")).unwrap_or(usize::MAX);
    let tag = format!("Distributed by {} OUT {} from {src_name}", label(id), k + 1);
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
        out.push(format!("i={tag}")); // homogenize puts it after s=, before the media.
        let m = out.iter().position(|l| l.starts_with("m=")).unwrap_or(out.len());
        let i = out.pop().unwrap();
        out.insert(m, i);
    }
    add_path_step(&mut out, src_name, &tag);
    sdp::rename(&out.join("\r\n"), name)
}

/// Adds the DA to the signal path (a=x-wbs-path / a=x-wbs-step, as the transmitters of the Tap write it): the path of
/// the source, then this copy. A source with no path (from the network) starts the path where it was received.
///
/// Why: the path view shows where each flow comes from.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::SRC;

    #[test]
    fn same_stream_new_sdp() {
        let a = copy_sdp(SRC, "32ME STREAM", "DA", 0, "STUDIO A");
        let b = copy_sdp(SRC, "32ME STREAM", "DA", 1, "STUDIO B");
        // The same stream.
        for c in [&a, &b] {
            let f = sdp::facts(c);
            assert_eq!((f.group.as_deref(), f.port, f.channels), (Some("239.1.1.1"), Some(5004), Some(8)));
        }
        // Its own name, its own session, the distribution in the session i= (the media i= does not change).
        assert_eq!(sdp::field(&a, "s"), Some("STUDIO A"));
        assert_ne!(sdp::field(&a, "o"), sdp::field(SRC, "o"));
        assert_ne!(sdp::field(&a, "o"), sdp::field(&b, "o"));
        assert!(sdp::field(&a, "o").unwrap().ends_with(" 7 IN IP4 10.0.0.9"));
        assert_eq!(sdp::field(&a, "i"), Some("Source: desk · Distributed by M605N OUT 1 from 32ME STREAM"));
        assert!(a.contains("i=media info"));
        // No session i= in the source: one is made, before the media.
        let bare = SRC.replace("i=Source: desk\r\n", "");
        let c = copy_sdp(&bare, "32ME STREAM", "DA.3", 7, "X");
        assert_eq!(sdp::field(&c, "i"), Some("Distributed by M605N.3 OUT 8 from 32ME STREAM"));
        assert!(c.find("i=Distributed").unwrap() < c.find("m=").unwrap());
        // The path: a source from the network starts where it was received, then the copy.
        assert!(a.contains("a=x-wbs-path:Received: AES67 stream \"32ME STREAM\" at 239.1.1.1:5004 → Distributed by M605N OUT 1"), "{a}");
        assert!(a.contains("a=x-wbs-step:1 Received: AES67 stream \"32ME STREAM\" at 239.1.1.1:5004\r\na=x-wbs-step:2 Distributed by M605N OUT 1"), "{a}");
        // A source with a path: the path continues.
        let pathed = SRC.replace("t=0 0\r\n", "t=0 0\r\na=x-wbs-path:Tone → Sent\r\na=x-wbs-step:1 Tone\r\na=x-wbs-step:2 Sent\r\n");
        let d = copy_sdp(&pathed, "32ME STREAM", "DA.2", 2, "Out");
        assert!(d.contains("a=x-wbs-path:Tone → Sent → Distributed by M605N.2 OUT 3"), "{d}");
        assert!(d.contains("a=x-wbs-step:2 Sent\r\na=x-wbs-step:3 Distributed by M605N.2 OUT 3"), "{d}");
    }
}
