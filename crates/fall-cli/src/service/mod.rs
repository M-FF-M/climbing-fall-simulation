//! Loopback HTTP host for the shared site and the native recording API.
//! The HTTP workers stay available to serve assets, report progress and
//! accept Stop while a separate thread advances the Rust world.
mod assets;
mod fit;
mod jobs;

use assets::Site;
use jobs::Jobs;
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    io::{Cursor, Read, Write},
    net::Ipv4Addr,
    path::PathBuf,
    sync::Arc,
    thread,
};
use tiny_http::{Header, Method, Request, Response, ResponseBox, Server, StatusCode};

const API: &str = "/api/v1";
const USAGE: &str = "Usage: fall serve [--port PORT] [--site-dir DIRECTORY]\nServes the site on 127.0.0.1. The default port is 8000. Use 0 for an available port.\nLooks for index.html beside the executable, then in the working directory.";
const MAX_INPUT: usize = 16 * 1024 * 1024;
type HttpResult = Result<ResponseBox, (u16, String)>;

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("valid response header")
}

fn json_response(status: u16, value: Value) -> ResponseBox {
    Response::from_data(serde_json::to_vec(&value).unwrap())
        .with_status_code(status)
        .with_header(header("Content-Type", "application/json"))
        .with_header(header("Cache-Control", "no-store"))
        .boxed()
}

fn bytes_response(bytes: Arc<[u8]>, mime: &str) -> ResponseBox {
    let len = bytes.len();
    Response::new(
        StatusCode(200),
        vec![header("Content-Type", mime)],
        Cursor::new(bytes),
        Some(len),
        None,
    )
    .with_chunked_threshold(usize::MAX)
    .boxed()
}

fn method_required(allow: &str) -> ResponseBox {
    json_response(405, json!({"error":"unsupported method for this resource"}))
        .with_header(header("Allow", allow))
}

fn field<'a>(req: &'a Request, name: &'static str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str())
}

struct Service {
    site: Site,
    jobs: Jobs,
    port: u16,
}

impl Service {
    fn handle(&self, req: &mut Request) -> HttpResult {
        let host = field(req, "Host").unwrap_or("");
        let local = host.eq_ignore_ascii_case(&format!("localhost:{}", self.port))
            || host == format!("127.0.0.1:{}", self.port)
            || (self.port == 80 && (host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1"));
        if !local
            || field(req, "Origin")
                .is_some_and(|origin| !origin.eq_ignore_ascii_case(&format!("http://{host}")))
        {
            return Err((
                403,
                "use the printed loopback address and its own origin".into(),
            ));
        }
        let url = req.url().to_owned();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let read = matches!(req.method(), Method::Get | Method::Head);
        if path == API {
            if !read {
                return Ok(method_required("GET, HEAD"));
            }
            return Ok(json_response(
                200,
                json!({"service":"fall","version":1,"runs":"/api/v1/runs",
                    "fit":"/api/v1/fit","scenarioVersions":[1,2,3,4,5,6]}),
            ));
        }
        if matches!(path, "/api/v1/runs" | "/api/v1/fit") {
            if req.method() != &Method::Post {
                return Ok(method_required("POST"));
            }
            if path == "/api/v1/fit" {
                return fit::ratings(&Self::json_body(req, 1024)?);
            }
            return self.start(req, query);
        }
        if let Some(tail) = path.strip_prefix("/api/v1/runs/") {
            let (id, action) = tail.split_once('/').unwrap_or((tail, ""));
            let job = id
                .parse()
                .ok()
                .and_then(|id| self.jobs.get(id))
                .ok_or_else(|| (404, "unknown run".into()))?;
            let response = match action {
                "" if read => json_response(200, job.status()),
                "stop" if req.method() == &Method::Post => {
                    job.stop();
                    json_response(200, job.status())
                }
                "capture" if read => bytes_response(job.result()?, "application/octet-stream")
                    .with_header(header("Cache-Control", "no-store"))
                    .with_header(header(
                        "Content-Disposition",
                        &format!("attachment; filename=\"fall-{}.fallcap\"", job.id),
                    )),
                "" | "capture" => method_required("GET, HEAD"),
                "stop" => method_required("POST"),
                _ => return Err((404, "unknown run resource".into())),
            };
            return Ok(response);
        }
        let asset = self
            .site
            .get(path)
            .ok_or_else(|| (404, "resource not found".into()))?;
        if !read {
            return Ok(method_required("GET, HEAD"));
        }
        Ok(bytes_response(Arc::clone(&asset.bytes), asset.mime)
            .with_header(header("Cache-Control", "no-cache")))
    }

    fn start(&self, req: &mut Request, query: &str) -> HttpResult {
        let stop = if query.is_empty() {
            None
        } else {
            Some(
                query
                    .strip_prefix("stopAt_s=")
                    .and_then(|s| s.parse::<f64>().ok())
                    .ok_or_else(|| (400, "expected stopAt_s in seconds".into()))?,
            )
        };
        let bytes = Self::json_body(req, MAX_INPUT)?;
        let job = self.jobs.start(&bytes, stop)?;
        Ok(json_response(202, job.status())
            .with_header(header("Location", &format!("{API}/runs/{}", job.id))))
    }

    fn json_body(req: &mut Request, limit: usize) -> Result<Vec<u8>, (u16, String)> {
        let mime = field(req, "Content-Type")
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap()
            .trim();
        if !mime.eq_ignore_ascii_case("application/json") {
            return Err((415, "send the request as application/json".into()));
        }
        let too_large = || (413, format!("request exceeds {limit} bytes"));
        if req.body_length().is_some_and(|n| n > limit) {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        req.as_reader()
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| (400, e.to_string()))?;
        if bytes.len() > limit {
            return Err(too_large());
        }
        Ok(bytes)
    }
}

/// A shortcut can start the portable executable from any working directory.
/// Keep the usual repository-root launch for a bare Cargo build. An explicit
/// --site-dir always takes precedence, including when that directory is invalid.
fn default_site() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .filter(|dir| dir.join("index.html").is_file())
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn serve(mut args: impl Iterator<Item = OsString>) -> Result<(), String> {
    let mut port = None;
    let mut root = None;
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            println!("{USAGE}");
            return Ok(());
        }
        if arg == "--port" && port.is_none() {
            port = Some(
                args.next()
                    .and_then(|v| v.to_str()?.parse::<u16>().ok())
                    .ok_or(USAGE)?,
            );
        } else if arg == "--site-dir" && root.is_none() {
            root = Some(PathBuf::from(args.next().ok_or(USAGE)?));
        } else {
            return Err(USAGE.into());
        }
    }
    let root = root.unwrap_or_else(default_site);
    let site = Site::load(&root).map_err(|e| {
        format!(
            "could not load the site from {}: {e}. Extract the whole package, run from the repository root or pass --site-dir.",
            root.display()
        )
    })?;
    let server = Server::http((Ipv4Addr::LOCALHOST, port.unwrap_or(8000)))
        .map_err(|e| format!("could not bind loopback: {e}"))?;
    let address = server.server_addr().to_ip().unwrap();
    let service = Service {
        site,
        jobs: Jobs::default(),
        port: address.port(),
    };
    println!("Serving http://{address}/");
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    let listen = || {
        for mut request in server.incoming_requests() {
            let response = service
                .handle(&mut request)
                .unwrap_or_else(|(status, message)| {
                    json_response(status, json!({"error":message}))
                });
            // A client may close a tab or drop a download. The solver and the
            // retained capture belong to the job and survive that connection.
            let _ = request.respond(response);
        }
    };
    thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(listen);
        }
        listen();
    });
    Ok(())
}
