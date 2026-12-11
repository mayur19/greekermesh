//! Routes. Health, device, local networks and the dashboard are done;
//! everything else answers 501 with the task that builds it.

use crate::http::{HttpRequest, HttpResponse};
use gm_common::json::Value;
use std::path::PathBuf;

/// (method, path pattern, task). `{id}` matches one segment.
pub const PLANNED: &[(&str, &str, &str)] = &[
    ("POST", "/v1/chat/completions", "GM-503"),
    ("POST", "/api/v1/batches", "GM-504"),
    ("GET", "/api/v1/catalog", "GM-505"),
    ("GET", "/api/v1/usage", "GM-506"),
    ("GET", "/api/v1/billing", "GM-460"),
    ("POST", "/api/v1/keys", "GM-502"),
    ("GET", "/api/v1/nodes", "GM-253"),
    ("POST", "/api/v1/nodes/register", "GM-252"),
    ("POST", "/api/v1/nodes/{id}/heartbeat", "GM-254"),
    ("GET", "/api/v1/clusters", "GM-555"),
    ("POST", "/api/v1/admin/nodes/{id}/qualify", "GM-256"),
    ("POST", "/api/v1/admin/nodes/{id}/suspend", "GM-262"),
    ("POST", "/api/v1/admin/pricing", "GM-312"),
    ("POST", "/api/v1/admin/settlements/{id}/close", "GM-456"),
    ("GET", "/api/v1/admin/fraud", "GM-408"),
    ("GET", "/api/v1/events", "GM-558"),
    ("GET", "/api/v1/privacy", "GM-512"),
];

fn matches(pattern: &str, path: &str) -> bool {
    let p: Vec<&str> = pattern.split('/').collect();
    let a: Vec<&str> = path.split('/').collect();
    p.len() == a.len() && p.iter().zip(&a).all(|(x, y)| (*x == "{id}" && !y.is_empty()) || x == y)
}

pub struct Router {
    pub port: u16,
    pub static_dir: PathBuf,
    pub data_dir: PathBuf,
    pub storage: &'static str,
}

impl Router {
    fn host_ok(&self, req: &HttpRequest) -> bool {
        match req.header("host") {
            Some(h) => h == format!("127.0.0.1:{}", self.port) || h == format!("localhost:{}", self.port),
            None => false,
        }
    }

    pub fn handle(&self, req: &HttpRequest) -> HttpResponse {
        // DNS-rebinding defence: only loopback host names are served.
        if !self.host_ok(req) {
            return HttpResponse::text(421, "unexpected Host header");
        }
        if req.method != "GET" && req.method != "POST" {
            return HttpResponse::text(405, "method not allowed");
        }
        match (req.method.as_str(), req.path.as_str()) {
            ("GET", "/api/v1/health") => {
                let v = Value::obj(vec![
                    ("status", Value::str("ok")),
                    ("version", Value::str(env!("CARGO_PKG_VERSION"))),
                    ("storage", Value::str(self.storage)),
                    ("mode", Value::str("development: simulated credits only")),
                ]);
                HttpResponse::json(200, v.to_json())
            }
            ("GET", "/api/v1/device") => HttpResponse::json(200, gm_probe::probe(&self.data_dir).to_value().to_json()),
            ("GET", "/api/v1/networks") => {
                let list: Vec<Value> = gm_catalog::scan(&self.data_dir.join("networks"))
                    .into_iter()
                    .map(|(name, info)| match info {
                        Ok(i) => i.to_value(&name),
                        Err(e) => Value::obj(vec![("name", Value::str(name)), ("error", Value::str(e.to_string()))]),
                    })
                    .collect();
                HttpResponse::json(200, Value::Arr(list).to_json())
            }
            ("GET", path) if !path.starts_with("/api/") && !path.starts_with("/v1/") => self.static_file(path),
            (m, path) => match PLANNED.iter().find(|(pm, pp, _)| *pm == m && matches(pp, path)) {
                Some((_, _, task)) => {
                    let v = Value::obj(vec![("error", Value::str("not_implemented")), ("task", Value::str(*task))]);
                    HttpResponse::json(501, v.to_json())
                }
                None => HttpResponse::text(404, "not found"),
            },
        }
    }

    fn static_file(&self, path: &str) -> HttpResponse {
        let name = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
        // Fixed allow-list: no path from the request reaches the filesystem.
        let (file, ctype) = match name {
            "index.html" => ("index.html", "text/html; charset=utf-8"),
            "app.js" => ("app.js", "text/javascript; charset=utf-8"),
            "style.css" => ("style.css", "text/css; charset=utf-8"),
            _ => return HttpResponse::text(404, "not found"),
        };
        match std::fs::read(self.static_dir.join(file)) {
            Ok(body) => HttpResponse { status: 200, content_type: ctype, body },
            Err(_) => HttpResponse::text(404, "not found"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(method: &str, path: &str, host: &str) -> HttpRequest {
        HttpRequest { method: method.into(), path: path.into(), query: String::new(), headers: vec![("Host".into(), host.into())], body: vec![] }
    }

    fn router() -> Router {
        Router { port: 7700, static_dir: PathBuf::from("/nonexistent"), data_dir: PathBuf::from("."), storage: "test" }
    }

    #[test]
    fn host_check_and_planned_routes() {
        let r = router();
        assert_eq!(r.handle(&req("GET", "/api/v1/health", "evil.example:7700")).status, 421);
        assert_eq!(r.handle(&req("GET", "/api/v1/health", "127.0.0.1:7700")).status, 200);
        let planned = r.handle(&req("POST", "/v1/chat/completions", "localhost:7700"));
        assert_eq!(planned.status, 501);
        assert!(String::from_utf8_lossy(&planned.body).contains("GM-503"));
        assert_eq!(r.handle(&req("POST", "/api/v1/nodes/abc/heartbeat", "localhost:7700")).status, 501);
        assert_eq!(r.handle(&req("GET", "/api/v1/nope", "localhost:7700")).status, 404);
        assert_eq!(r.handle(&req("GET", "/../../etc/passwd", "localhost:7700")).status, 404);
        assert_eq!(r.handle(&req("DELETE", "/api/v1/health", "localhost:7700")).status, 405);
    }
}
