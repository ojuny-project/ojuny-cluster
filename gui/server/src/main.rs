#[path = "../../engine/src/lib.rs"]
mod engine;

use engine::*;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const INDEX_HTML: &str = include_str!("../../frontend/index.html");
const APP_JS: &str = include_str!("../../frontend/app.js");
const STYLE_CSS: &str = include_str!("../../frontend/style.css");

#[derive(Clone)]
struct Config {
    mode: String,
    flake: PathBuf,
    bind: String,
    port: u16,
    token: String,
    pam_service: String,
    state_dir: PathBuf,
    selected_node: String,
    frontend_dir: Option<PathBuf>,
    theme_file: Option<PathBuf>,
}

fn default_theme() -> Json {
    let mut theme = Json::obj();
    theme.set("name", Json::s("oxocarbon-dark"));
    for (key, value) in [
        ("base00", "#161616"),
        ("base01", "#262626"),
        ("base02", "#393939"),
        ("base03", "#525252"),
        ("base04", "#dde1e6"),
        ("base05", "#f2f4f8"),
        ("base06", "#ffffff"),
        ("base07", "#08bdba"),
        ("base08", "#ff7eb6"),
        ("base09", "#ee5396"),
        ("base0A", "#ff7eb6"),
        ("base0B", "#42be65"),
        ("base0C", "#3ddbd9"),
        ("base0D", "#4589ff"),
        ("base0E", "#be95ff"),
        ("base0F", "#ff7eb6"),
    ] {
        theme.set(key, Json::s(value));
    }
    theme
}

fn load_theme(cfg: &Config) -> Json {
    if let Some(path) = &cfg.theme_file {
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(value) = parse(&text) {
                if value.get("base00").is_some() {
                    let mut theme = Json::obj();
                    if let Some(name) = value.get("name").and_then(|v| v.as_str()) {
                        theme.set("name", Json::s(name));
                    } else {
                        theme.set("name", Json::s("stylix"));
                    }
                    for key in [
                        "base00", "base01", "base02", "base03", "base04", "base05", "base06", "base07",
                        "base08", "base09", "base0A", "base0B", "base0C", "base0D", "base0E", "base0F",
                    ] {
                        if let Some(color) = value.get(key).and_then(|v| v.as_str()) {
                            let normalized = if color.starts_with('#') {
                                color.to_string()
                            } else {
                                format!("#{}", color)
                            };
                            theme.set(key, Json::s(&normalized));
                        }
                    }
                    return theme;
                }
            }
        }
    }
    default_theme()
}

fn frontend_content(cfg: &Config, name: &str, fallback: &str) -> String {
    if let Some(dir) = &cfg.frontend_dir {
        if let Ok(bytes) = fs::read(dir.join(name)) {
            return String::from_utf8_lossy(&bytes).to_string();
        }
    }
    fallback.to_string()
}

fn frontend_signature(dir: &Option<PathBuf>) -> u128 {
    let Some(dir) = dir else {
        return 0;
    };
    let mut signature = 0u128;
    for name in ["index.html", "app.js", "style.css"] {
        if let Ok(metadata) = fs::metadata(dir.join(name)) {
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            signature = signature.wrapping_add(modified).wrapping_add(metadata.len() as u128);
        }
    }
    signature
}

#[derive(Clone)]
struct Session {
    csrf: String,
    user: String,
    uid: Option<String>,
    gid: Option<String>,
}

struct Terminal {
    input: Mutex<std::process::ChildStdin>,
    child: Mutex<std::process::Child>,
    output: Arc<Mutex<String>>,
}

struct AppState {
    cfg: Config,
    repo: Repo,
    sessions: Mutex<HashMap<String, Session>>,
    staged: Mutex<HashMap<String, BTreeMap<String, String>>>,
    jobs: Mutex<Vec<Json>>,
    events: Mutex<Vec<Json>>,
    next_job: Mutex<u64>,
    login_failures: Mutex<HashMap<String, (u32, u64)>>,
    job_lock: Mutex<()>,
    terminals: Mutex<HashMap<String, Terminal>>,
    provisions: Mutex<Vec<Json>>,
}

struct Request {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: String,
}

fn now_text() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    format!("{}", secs)
}

fn random_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    format!("{}{:x}{:x}", prefix, nanos, pid)
}

fn url_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&value[i + 1..i + 3], 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn parse_query(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for part in query.split('&') {
        if part.is_empty() {
            continue;
        }
        let mut pieces = part.splitn(2, '=');
        let key = url_decode(pieces.next().unwrap_or(""));
        let value = url_decode(pieces.next().unwrap_or(""));
        map.insert(key, value);
    }
    map
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end;
    loop {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buffer.len() > 1024 * 1024 {
            return None;
        }
    }
    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = head.lines();
    let first = lines.next()?.trim();
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), parse_query(q)),
        None => (target.clone(), HashMap::new()),
    };
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((key, value)) = line.split_once(':') {
            headers.insert(key.trim().to_lowercase(), value.trim().to_string());
        }
    }
    let length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body_bytes = buffer[header_end..].to_vec();
    while body_bytes.len() < length {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        body_bytes.extend_from_slice(&chunk[..n]);
    }
    body_bytes.truncate(length);
    let body = String::from_utf8_lossy(&body_bytes).to_string();
    Some(Request {
        method,
        path,
        query,
        headers,
        body,
    })
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
    extra: &[(&str, String)],
) {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        _ => "OK",
    };
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n",
        status,
        reason,
        content_type,
        body.len()
    );
    for (key, value) in extra {
        head.push_str(&format!("{}: {}\r\n", key, value));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn respond_json(stream: &mut TcpStream, status: u16, value: &Json, extra: &[(&str, String)]) {
    respond(stream, status, "application/json", &dump(value), extra);
}

fn session_cookie(req: &Request) -> Option<String> {
    let header = req.headers.get("cookie")?;
    for part in header.split(';') {
        let trimmed = part.trim();
        if let Some(value) = trimmed.strip_prefix("oc_session=") {
            return Some(value.to_string());
        }
    }
    None
}

fn current_session(state: &AppState, req: &Request) -> Option<(String, Session)> {
    let id = session_cookie(req)?;
    let sessions = state.sessions.lock().unwrap();
    sessions.get(&id).cloned().map(|session| (id, session))
}

fn audit(state: &AppState, session: &Session, action: &str) {
    let _ = fs::create_dir_all(&state.cfg.state_dir);
    let path = state.cfg.state_dir.join("audit.log");
    let line = format!("{}\t{}\t{}\n", now_text(), session.user, action);
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in input.bytes() {
        if byte == b'=' || byte.is_ascii_whitespace() {
            continue;
        }
        let index = alphabet.iter().position(|c| *c == byte)? as u32;
        buffer = (buffer << 6) | index;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn save_provisions(state: &AppState) {
    let provisions = state.provisions.lock().unwrap().clone();
    let _ = fs::create_dir_all(&state.cfg.state_dir);
    let _ = fs::write(
        state.cfg.state_dir.join("provisions.json"),
        dump(&Json::Arr(provisions)),
    );
}

fn save_jobs(state: &AppState) {
    let jobs = state.jobs.lock().unwrap().clone();
    let _ = fs::create_dir_all(&state.cfg.state_dir);
    let _ = fs::write(state.cfg.state_dir.join("jobs.json"), dump(&Json::Arr(jobs)));
}

fn check_origin(req: &Request) -> Result<(), String> {
    if let Some(origin) = req.headers.get("origin") {
        let host = req.headers.get("host").cloned().unwrap_or_default();
        let http = format!("http://{}", host);
        let https = format!("https://{}", host);
        if origin != &http && origin != &https {
            return Err("cross-origin request rejected".to_string());
        }
    }
    Ok(())
}

fn throttled(state: &AppState, key: &str) -> bool {
    let failures = state.login_failures.lock().unwrap();
    if let Some((count, until)) = failures.get(key) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        return *count >= 5 && now < *until;
    }
    false
}

fn record_login_failure(state: &AppState, key: &str) {
    let mut failures = state.login_failures.lock().unwrap();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let entry = failures.entry(key.to_string()).or_insert((0, 0));
    entry.0 += 1;
    if entry.0 >= 5 {
        entry.1 = now + 30;
    }
}

fn push_event(state: &AppState, value: Json) {
    let mut events = state.events.lock().unwrap();
    events.push(value);
    if events.len() > 200 {
        let drain = events.len() - 200;
        events.drain(0..drain);
    }
}

fn repo_root(state: &AppState) -> &Path {
    &state.cfg.flake
}

fn worker_command(
    state: &AppState,
    session: &Session,
    worker_args: &[String],
    stdin_data: Option<&str>,
) -> Result<Json, String> {
    let exe = std::env::var("OJUNY_CLUSTER_GUI_BIN")
        .map(PathBuf::from)
        .ok()
        .or_else(|| std::env::current_exe().ok())
        .ok_or_else(|| "cannot locate GUI binary".to_string())?;
    let mut command;
    if state.cfg.mode == "service" {
        if let (Some(uid), Some(gid)) = (&session.uid, &session.gid) {
            command = Command::new("setpriv");
            command
                .arg(format!("--reuid={}", uid))
                .arg(format!("--regid={}", gid))
                .arg("--clear-groups")
                .arg(&exe);
        } else {
            command = Command::new(&exe);
        }
    } else {
        command = Command::new(&exe);
    }
    command.arg("worker").arg("--root").arg(&state.cfg.flake);
    for arg in worker_args {
        command.arg(arg);
    }
    command
        .stdin(if stdin_data.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| format!("worker spawn: {}", e))?;
    if let Some(data) = stdin_data {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(data.as_bytes());
        }
    }
    let output = child.wait_with_output().map_err(|e| format!("worker wait: {}", e))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if stdout.is_empty() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    parse(&stdout).map_err(|e| format!("worker response: {} ({})", e, stdout))
}

fn worker_main(args: &[String]) -> i32 {
    let mut root = PathBuf::from(".");
    let mut rest: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--root" && i + 1 < args.len() {
            root = PathBuf::from(&args[i + 1]);
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    if rest.is_empty() {
        println!("{{\"ok\":false,\"error\":\"missing worker command\"}}");
        return 2;
    }
    let mut input = String::new();
    if rest[0] == "save" || rest[0] == "exec" || rest[0] == "secret" {
        let _ = std::io::stdin().read_to_string(&mut input);
    }
    match rest[0].as_str() {
        "save" => {
            let parsed = match parse(if input.trim().is_empty() { "{}" } else { &input }) {
                Ok(v) => v,
                Err(e) => {
                    println!("{}", dump(&error_json(&e)));
                    return 1;
                }
            };
            let mut files = BTreeMap::new();
            if let Some(obj) = parsed.get("files").and_then(|v| v.as_obj()) {
                for (key, value) in obj {
                    if let Some(text) = value.as_str() {
                        files.insert(key.clone(), text.to_string());
                    }
                }
            }
            match save_staged(&root, &files) {
                Ok(saved) => {
                    let mut out = Json::obj();
                    out.set("ok", Json::b(true));
                    out.set("saved", Json::Arr(saved.into_iter().map(Json::Str).collect()));
                    println!("{}", dump(&out));
                    0
                }
                Err(e) => {
                    println!("{}", dump(&error_json(&e)));
                    1
                }
            }
        }
        "exec" => {
            let parsed = match parse(if input.trim().is_empty() { "{}" } else { &input }) {
                Ok(v) => v,
                Err(e) => {
                    println!("{}", dump(&error_json(&e)));
                    return 1;
                }
            };
            let program = parsed.get("program").and_then(|v| v.as_str()).unwrap_or("");
            let cwd = parsed.get("cwd").and_then(|v| v.as_str()).unwrap_or(".");
            let mut command = Command::new(program);
            if let Some(args) = parsed.get("args").and_then(|v| v.as_arr()) {
                for arg in args {
                    if let Some(text) = arg.as_str() {
                        command.arg(text);
                    }
                }
            }
            if let Some(env) = parsed.get("env").and_then(|v| v.as_obj()) {
                for (key, value) in env {
                    if let Some(text) = value.as_str() {
                        command.env(key, text);
                    }
                }
            }
            command.current_dir(cwd);
            match command.output() {
                Ok(output) => {
                    let mut out = Json::obj();
                    out.set("ok", Json::b(output.status.success()));
                    out.set("code", Json::n(output.status.code().unwrap_or(-1) as f64));
                    out.set("stdout", Json::s(&String::from_utf8_lossy(&output.stdout)));
                    out.set("stderr", Json::s(&String::from_utf8_lossy(&output.stderr)));
                    println!("{}", dump(&out));
                    0
                }
                Err(e) => {
                    println!("{}", dump(&error_json(&format!("exec {}: {}", program, e))));
                    1
                }
            }
        }
        "secret" => {
            let parsed = match parse(if input.trim().is_empty() { "{}" } else { &input }) {
                Ok(v) => v,
                Err(e) => {
                    println!("{}", dump(&error_json(&e)));
                    return 1;
                }
            };
            let plaintext = parsed.get("plaintext").and_then(|v| v.as_str()).unwrap_or("");
            let name = parsed.get("name").and_then(|v| v.as_str()).unwrap_or("secret");
            let tmp_dir = std::env::temp_dir().join(format!("ojuny-cluster-secret-{}-{}", std::process::id(), now_text()));
            let _ = fs::create_dir_all(&tmp_dir);
            let file = tmp_dir.join(format!("{}.yaml", name));
            let body = format!("{}: |\n{}\n", name, plaintext.lines().collect::<Vec<_>>().join("\n  "));
            let result = (|| -> Result<String, String> {
                fs::write(&file, body).map_err(|e| format!("temp secret: {}", e))?;
                let output = Command::new("sops")
                    .arg("--encrypt")
                    .arg("--in-place")
                    .arg(&file)
                    .output()
                    .map_err(|e| format!("sops: {}", e))?;
                if !output.status.success() {
                    return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
                }
                fs::read_to_string(&file).map_err(|e| format!("encrypted secret: {}", e))
            })();
            let _ = fs::remove_dir_all(&tmp_dir);
            match result {
                Ok(content) => {
                    let mut out = Json::obj();
                    out.set("ok", Json::b(true));
                    out.set("content", Json::s(&content));
                    println!("{}", dump(&out));
                    0
                }
                Err(e) => {
                    println!("{}", dump(&error_json(&e)));
                    1
                }
            }
        }
        _ => {
            println!("{}", dump(&error_json("unknown worker command")));
            2
        }
    }
}

fn error_json(message: &str) -> Json {
    let mut out = Json::obj();
    out.set("ok", Json::b(false));
    out.set("error", Json::s(message));
    out
}

fn ok_json() -> Json {
    let mut out = Json::obj();
    out.set("ok", Json::b(true));
    out
}

fn require_csrf(req: &Request, session: &Session) -> Result<(), String> {
    if req.method == "POST" || req.method == "DELETE" || req.method == "PUT" {
        if req.path == "/api/session" {
            return check_origin(req);
        }
        check_origin(req)?;
        let token = req.headers.get("x-csrf-token").cloned().unwrap_or_default();
        if token != session.csrf {
            return Err("invalid CSRF token".to_string());
        }
    }
    Ok(())
}

fn staged_for(state: &AppState, sid: &str) -> BTreeMap<String, String> {
    state.staged.lock().unwrap().get(sid).cloned().unwrap_or_default()
}

fn stage(repo: &Repo, state: &AppState, sid: &str, path: &str, content: Option<String>) -> Result<(), String> {
    repo.resolve(path)?;
    let entry = match content {
        Some(text) => text,
        None => DELETE_SENTINEL.to_string(),
    };
    let mut staged = state.staged.lock().unwrap();
    staged.entry(sid.to_string()).or_default().insert(path.to_string(), entry);
    Ok(())
}

fn list_diff(repo: &Repo, staged: &BTreeMap<String, String>) -> Json {
    let mut out = Json::arr();
    for (path, content) in staged {
        let old = repo.read(path).unwrap_or_default();
        let new_text = if content == DELETE_SENTINEL { DELETE_SENTINEL } else { content.as_str() };
        let mut item = Json::obj();
        item.set("path", Json::s(path));
        item.set("deleted", Json::b(content == DELETE_SENTINEL));
        item.set("diff", Json::s(&diff_text(path, &old, new_text)));
        out.push(item);
    }
    out
}

fn interp(text: &str) -> String {
    text.to_string()
}

fn stage_node_components(state: &AppState, sid: &str, name: &str, body: &Json) -> Result<(), String> {
    let components = body.get("components").map(|v| v.str_list()).unwrap_or_default();
    let path = format!("nodes/{}/imports.nix", name);
    let current = state.repo.read(&path).unwrap_or_else(|_| node_imports_nix(name, &[]));
    let content = set_node_components(&current, name, &components);
    stage(&state.repo, state, sid, &path, Some(content))
}

fn handle_request(state: &Arc<AppState>, stream: &mut TcpStream, req: Request) {
    let path = req.path.clone();
    if req.method == "GET" && path == "/" {
        let content = frontend_content(&state.cfg, "index.html", INDEX_HTML);
        respond(stream, 200, "text/html; charset=utf-8", &content, &[]);
        return;
    }
    if req.method == "GET" && path == "/app.js" {
        let content = frontend_content(&state.cfg, "app.js", APP_JS);
        respond(stream, 200, "application/javascript", &content, &[]);
        return;
    }
    if req.method == "GET" && path == "/style.css" {
        let content = frontend_content(&state.cfg, "style.css", STYLE_CSS);
        respond(stream, 200, "text/css", &content, &[]);
        return;
    }
    if req.method == "GET" && path == "/codemirror.js" {
        if let Ok(file) = std::env::var("OJUNY_CLUSTER_CODEMIRROR_JS") {
            if let Ok(content) = fs::read_to_string(file) {
                respond(stream, 200, "application/javascript", &content, &[]);
                return;
            }
        }
        respond_json(stream, 404, &error_json("codemirror not available"), &[]);
        return;
    }
    if req.method == "GET" && path == "/codemirror.css" {
        if let Ok(file) = std::env::var("OJUNY_CLUSTER_CODEMIRROR_CSS") {
            if let Ok(content) = fs::read_to_string(file) {
                respond(stream, 200, "text/css", &content, &[]);
                return;
            }
        }
        respond_json(stream, 404, &error_json("codemirror not available"), &[]);
        return;
    }

    if path == "/api/theme" && req.method == "GET" {
        respond_json(stream, 200, &load_theme(&state.cfg), &[]);
        return;
    }

    if path == "/api/session" && req.method == "POST" {
        let body = parse(if req.body.is_empty() { "{}" } else { &req.body }).unwrap_or_else(|_| Json::obj());
        if state.cfg.mode == "run" {
            let token = body
                .get("token")
                .and_then(|v| v.as_str())
                .map(|v| v.to_string())
                .or_else(|| req.query.get("token").cloned())
                .unwrap_or_default();
            if token != state.cfg.token {
                respond_json(stream, 401, &error_json("invalid token"), &[]);
                return;
            }
            let sid = random_id("s");
            let csrf = random_id("c");
            let session = Session {
                csrf: csrf.clone(),
                user: "local".to_string(),
                uid: None,
                gid: None,
            };
            state.sessions.lock().unwrap().insert(sid.clone(), session.clone());
            let mut out = Json::obj();
            out.set("authenticated", Json::b(true));
            out.set("mode", Json::s(&state.cfg.mode));
            out.set("user", Json::s(&session.user));
            out.set("csrf", Json::s(&session.csrf));
            out.set("flakePath", Json::s(&state.cfg.flake.to_string_lossy()));
            out.set("selectedNode", Json::s(&state.cfg.selected_node));
            respond_json(
                stream,
                200,
                &out,
                &[("Set-Cookie", format!("oc_session={}; Path=/; HttpOnly; SameSite=Strict", sid))],
            );
        } else {
            let username = body.get("username").and_then(|v| v.as_str()).unwrap_or("");
            let password = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
            if username.is_empty() || password.is_empty() {
                respond_json(stream, 401, &error_json("username and password required"), &[]);
                return;
            }
            if throttled(state, username) {
                respond_json(stream, 401, &error_json("too many login attempts; try again later"), &[]);
                return;
            }
            let mut child = match Command::new("pamtester")
                .arg(&state.cfg.pam_service)
                .arg(username)
                .arg("authenticate")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(child) => child,
                Err(e) => {
                    respond_json(stream, 500, &error_json(&format!("pamtester: {}", e)), &[]);
                    return;
                }
            };
            if let Some(mut stdin) = child.stdin.take() {
                let _ = writeln!(stdin, "{}", password);
            }
            let ok = child.wait().map(|s| s.success()).unwrap_or(false);
            if !ok {
                record_login_failure(state, username);
                respond_json(stream, 401, &error_json("authentication failed"), &[]);
                return;
            }
            state.login_failures.lock().unwrap().remove(username);
            let uid = command_stdout("id", &["-u", username]);
            let gid = command_stdout("id", &["-g", username]);
            let sid = random_id("s");
            let csrf = random_id("c");
            let session = Session {
                csrf: csrf.clone(),
                user: username.to_string(),
                uid,
                gid,
            };
            state.sessions.lock().unwrap().insert(sid.clone(), session.clone());
            audit(state, &session, "login");
            let mut out = Json::obj();
            out.set("authenticated", Json::b(true));
            out.set("mode", Json::s(&state.cfg.mode));
            out.set("user", Json::s(&session.user));
            out.set("csrf", Json::s(&session.csrf));
            out.set("flakePath", Json::s(&state.cfg.flake.to_string_lossy()));
            out.set("selectedNode", Json::s(&state.cfg.selected_node));
            respond_json(
                stream,
                200,
                &out,
                &[("Set-Cookie", format!("oc_session={}; Path=/; HttpOnly; SameSite=Strict", sid))],
            );
        }
        return;
    }

    if path == "/api/provision/register" && req.method == "POST" {
        if let Ok(expected) = std::env::var("OJUNY_CLUSTER_PROVISION_TOKEN") {
            if !expected.is_empty() {
                let provided = req.headers.get("x-provision-token").cloned().unwrap_or_default();
                if provided != expected {
                    respond_json(stream, 403, &error_json("invalid provision token"), &[]);
                    return;
                }
            }
        }
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let hardware = body
            .get("hardwareBase64")
            .and_then(|v| v.as_str())
            .and_then(decode_base64)
            .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
            .unwrap_or_default();
        let scan = state.repo.scan();
        let mut names: Vec<String> = scan
            .get("nodes")
            .and_then(|v| v.as_obj())
            .map(|nodes| nodes.keys().cloned().collect())
            .unwrap_or_default();
        {
            let provisions = state.provisions.lock().unwrap();
            for item in provisions.iter() {
                if item.get("status").and_then(|v| v.as_str()) != Some("installed") {
                    if let Some(node) = item.get("node").and_then(|v| v.as_str()) {
                        names.push(node.to_string());
                    }
                }
            }
        }
        let name = lowest_node_name(&names);
        let mut files = BTreeMap::new();
        files.insert(format!("nodes/{}/host.nix", name), node_host_nix_opts(&name, "node", "x86_64-linux", "10.44.0.10", false, false, false));
        files.insert(format!("nodes/{}/hardware.nix", name), node_hardware_nix_with_raw(&name, &hardware));
        files.insert(format!("nodes/{}/base-imports.nix", name), node_base_imports_nix(&name, "node"));
        files.insert(format!("nodes/{}/imports.nix", name), node_imports_nix(&name, &[]));
        if let Err(e) = engine::save_staged(&state.cfg.flake, &files) {
            respond_json(stream, 400, &error_json(&e), &[]);
            return;
        }
        let id = random_id("p");
        let mut record = Json::obj();
        record.set("id", Json::s(&id));
        record.set("node", Json::s(&name));
        record.set("status", Json::s("linked"));
        record.set("time", Json::s(&now_text()));
        state.provisions.lock().unwrap().push(record.clone());
        save_provisions(state);
        push_event(state, {
            let mut ev = Json::obj();
            ev.set("type", Json::s("provision"));
            ev.set("id", Json::s(&id));
            ev.set("node", Json::s(&name));
            ev.set("status", Json::s("linked"));
            ev
        });
        respond_json(stream, 200, &record, &[]);
        return;
    }

    if let Some(rest) = path.strip_prefix("/api/provision/") {
        if req.method == "GET" {
            let provisions = state.provisions.lock().unwrap();
            if let Some(record) = provisions.iter().find(|item| item.get("id").and_then(|v| v.as_str()) == Some(rest)) {
                respond_json(stream, 200, record, &[]);
                return;
            }
            respond_json(stream, 404, &error_json("provision not found"), &[]);
            return;
        }
        if req.method == "POST" && rest.ends_with("/installed") {
            let id = rest.trim_end_matches("/installed");
            let mut found = false;
            {
                let mut provisions = state.provisions.lock().unwrap();
                for item in provisions.iter_mut() {
                    if item.get("id").and_then(|v| v.as_str()) == Some(id) {
                        item.set("status", Json::s("installed"));
                        found = true;
                    }
                }
            }
            if found {
                save_provisions(state);
                let mut out = Json::obj();
                out.set("ok", Json::b(true));
                respond_json(stream, 200, &out, &[]);
                return;
            }
            respond_json(stream, 404, &error_json("provision not found"), &[]);
            return;
        }
    }

    if path == "/api/session" && req.method == "GET" {
        let auth = current_session(state, &req);
        let mut out = Json::obj();
        out.set("authenticated", Json::b(auth.is_some()));
        out.set("mode", Json::s(&state.cfg.mode));
        out.set("flakePath", Json::s(&state.cfg.flake.to_string_lossy()));
        out.set("selectedNode", Json::s(&state.cfg.selected_node));
        if let Some((_, session)) = auth {
            out.set("user", Json::s(&session.user));
            out.set("csrf", Json::s(&session.csrf));
        }
        respond_json(stream, 200, &out, &[]);
        return;
    }

    let (sid, session) = match current_session(state, &req) {
        Some(value) => value,
        None => {
            respond_json(stream, 401, &error_json("not authenticated"), &[]);
            return;
        }
    };
    if let Err(e) = require_csrf(&req, &session) {
        respond_json(stream, 403, &error_json(&e), &[]);
        return;
    }

    if path == "/api/session" && req.method == "DELETE" {
        state.sessions.lock().unwrap().remove(&sid);
        respond_json(stream, 200, &ok_json(), &[]);
        return;
    }

    if path == "/api/nix/scan" && req.method == "GET" {
        let bridge = std::env::var("OJUNY_CLUSTER_ENGINE_BRIDGE").unwrap_or_default();
        let output = Command::new(&bridge)
            .args(["scan", &state.cfg.flake.to_string_lossy()])
            .output();
        match output {
            Ok(result) if result.status.success() => {
                let text = String::from_utf8_lossy(&result.stdout).to_string();
                match parse(text.trim()) {
                    Ok(value) => respond_json(stream, 200, &value, &[]),
                    Err(e) => respond_json(stream, 500, &error_json(&e), &[]),
                }
            }
            Ok(result) => respond_json(
                stream,
                500,
                &error_json(&String::from_utf8_lossy(&result.stderr)),
                &[],
            ),
            Err(e) => respond_json(stream, 500, &error_json(&format!("engine bridge: {}", e)), &[]),
        }
        return;
    }

    if path == "/api/nix/diagnostics" && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let rel_path = body.get("path").and_then(|v| v.as_str()).unwrap_or("flake.nix");
        let content = body.get("content").and_then(|v| v.as_str()).unwrap_or("");
        let mut out = Json::obj();
        match nixd_diagnostics(&state.cfg.flake, rel_path, content) {
            Ok(diagnostics) => {
                out.set("ok", Json::b(true));
                out.set("diagnostics", diagnostics);
            }
            Err(e) => {
                out.set("ok", Json::b(false));
                out.set("error", Json::s(&e));
            }
        }
        respond_json(stream, 200, &out, &[]);
        return;
    }

    if path == "/api/nix/check" && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let content = body.get("content").and_then(|v| v.as_str()).unwrap_or("");
        let mut out = Json::obj();
        match validate_nix(content) {
            Ok(()) => {
                out.set("ok", Json::b(true));
                out.set("error", Json::s(""));
            }
            Err(e) => {
                out.set("ok", Json::b(false));
                out.set("error", Json::s(&e));
            }
        }
        respond_json(stream, 200, &out, &[]);
        return;
    }

    if path == "/api/cluster" && req.method == "GET" {
        let mut scan = state.repo.scan();
        let staged = staged_for(state, &sid);
        let mut files = Json::arr();
        for key in staged.keys() {
            files.push(Json::s(key));
        }
        scan.set("staged", files);
        respond_json(stream, 200, &scan, &[]);
        return;
    }

    if path == "/api/diff" && req.method == "GET" {
        let staged = staged_for(state, &sid);
        let diff = list_diff(&state.repo, &staged);
        respond_json(stream, 200, &diff, &[]);
        return;
    }

    if path == "/api/stage" && req.method == "POST" {
        let body = match parse(&req.body) { Ok(v) => v, Err(e) => { respond_json(stream, 400, &error_json(&e), &[]); return; } };
        let rel = body.get("path").and_then(|v| v.as_str()).unwrap_or("");
        let content = body.get("content").and_then(|v| v.as_str()).map(|v| v.to_string());
        match stage(&state.repo, state, &sid, rel, content) {
            Ok(_) => {
                audit(state, &session, &format!("stage {}", rel));
                let staged = staged_for(state, &sid);
                respond_json(stream, 200, &list_diff(&state.repo, &staged), &[]);
            }
            Err(e) => respond_json(stream, 400, &error_json(&e), &[]),
        }
        return;
    }

    if path == "/api/discard" && req.method == "POST" {
        state.staged.lock().unwrap().remove(&sid);
        respond_json(stream, 200, &ok_json(), &[]);
        return;
    }

    if path == "/api/save" && req.method == "POST" {
        let staged = staged_for(state, &sid);
        let mut files = Json::obj();
        for (key, value) in &staged {
            files.set(key, Json::s(value));
        }
        let mut payload = Json::obj();
        payload.set("files", files);
        match worker_command(state, &session, &["save".to_string()], Some(&dump(&payload))) {
            Ok(result) if result.get("ok").and_then(|v| v.as_bool()) == Some(true) => {
                let saved = result.get("saved").map(|v| v.str_list()).unwrap_or_default();
                state.staged.lock().unwrap().remove(&sid);
                audit(state, &session, &format!("save {}", saved.join(",")));
                push_event(state, {
                    let mut ev = Json::obj();
                    ev.set("type", Json::s("save"));
                    ev.set("files", Json::Arr(saved.iter().map(|v| Json::s(v)).collect()));
                    ev
                });
                respond_json(stream, 200, &result, &[]);
            }
            Ok(result) => respond_json(stream, 400, &result, &[]),
            Err(e) => respond_json(stream, 500, &error_json(&e), &[]),
        }
        return;
    }

    if path == "/api/nodes" && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let scan = state.repo.scan();
        let existing: Vec<String> = scan
            .get("nodes")
            .and_then(|v| v.as_obj())
            .map(|nodes| nodes.keys().cloned().collect())
            .unwrap_or_default();
        let requested = body.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let name = if requested.is_empty() {
            lowest_node_name(&existing)
        } else {
            requested
        };
        let role = body.get("role").and_then(|v| v.as_str()).unwrap_or("node");
        let system = body.get("system").and_then(|v| v.as_str()).unwrap_or("x86_64-linux");
        let address = body.get("address").and_then(|v| v.as_str()).unwrap_or("10.44.0.10");
        if node_number(&name).is_none() {
            respond_json(stream, 400, &error_json("node name must be node-01 through node-99"), &[]);
            return;
        }
        if state.repo.root.join("nodes").join(&name).exists() {
            respond_json(stream, 400, &error_json("node already exists"), &[]);
            return;
        }
        let master = role == "master";
        let files = [
            ("host.nix", node_host_nix_opts(&name, role, system, address, master, master, master)),
            ("hardware.nix", node_hardware_nix(&name)),
            ("base-imports.nix", node_base_imports_nix(&name, role)),
            ("imports.nix", node_imports_nix(&name, &[])),
        ];
        for (file, content) in files {
            let _ = stage(&state.repo, state, &sid, &format!("nodes/{}/{}", name, file), Some(content));
        }
        audit(state, &session, &format!("stage node {}", name));
        let mut out = state.repo.scan();
        out.set("createdNode", Json::s(&name));
        respond_json(stream, 200, &out, &[]);
        return;
    }

    if let Some(rest) = path.strip_prefix("/api/nodes/") {
        let parts: Vec<&str> = rest.split('/').collect();
        let name = parts.first().copied().unwrap_or("");
        if parts.get(1) == Some(&"components") && req.method == "POST" {
            let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
            match stage_node_components(state, &sid, name, &body) {
                Ok(_) => respond_json(stream, 200, &state.repo.scan(), &[]),
                Err(e) => respond_json(stream, 400, &error_json(&e), &[]),
            }
            return;
        }
        if parts.get(1) == Some(&"status") && parts.get(2).is_none() && req.method == "GET" {
            let Some(node) = state.repo.node(name) else {
                respond_json(stream, 404, &error_json("node not found"), &[]);
                return;
            };
            let address = node.get("address").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let up = if address.is_empty() {
                false
            } else {
                Command::new("ping")
                    .args(["-c", "1", "-W", "1", &address])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|status| status.success())
                    .unwrap_or(false)
            };
            let mut out = Json::obj();
            out.set("node", Json::s(name));
            out.set("address", Json::s(&address));
            out.set("up", Json::b(up));
            out.set("role", node.get("role").cloned().unwrap_or(Json::Null));
            out.set("components", node.get("components").cloned().unwrap_or_else(Json::arr));
            respond_json(stream, 200, &out, &[]);
            return;
        }
        if parts.get(1) == Some(&"terminal") && parts.get(2) == Some(&"open") && req.method == "POST" {
            let Some(node) = state.repo.node(name) else {
                respond_json(stream, 404, &error_json("node not found"), &[]);
                return;
            };
            let address = node.get("address").and_then(|v| v.as_str()).unwrap_or("");
            if address.is_empty() {
                respond_json(stream, 400, &error_json("node has no overlay address"), &[]);
                return;
            }
            let mut child = match Command::new("ssh")
                .args([
                    "-tt",
                    "-o",
                    "BatchMode=yes",
                    "-o",
                    "ConnectTimeout=5",
                    &format!("root@{}", address),
                    "bash",
                    "-l",
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(child) => child,
                Err(e) => {
                    respond_json(stream, 500, &error_json(&format!("ssh: {}", e)), &[]);
                    return;
                }
            };
            let stdin = match child.stdin.take() {
                Some(stdin) => stdin,
                None => {
                    respond_json(stream, 500, &error_json("terminal stdin unavailable"), &[]);
                    return;
                }
            };
            let output = Arc::new(Mutex::new(String::new()));
            if let Some(mut stdout) = child.stdout.take() {
                let output = Arc::clone(&output);
                thread::spawn(move || {
                    let mut buffer = [0u8; 1024];
                    loop {
                        match stdout.read(&mut buffer) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => output.lock().unwrap().push_str(&String::from_utf8_lossy(&buffer[..n])),
                        }
                    }
                });
            }
            if let Some(mut stderr) = child.stderr.take() {
                let output = Arc::clone(&output);
                thread::spawn(move || {
                    let mut buffer = [0u8; 1024];
                    loop {
                        match stderr.read(&mut buffer) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => output.lock().unwrap().push_str(&String::from_utf8_lossy(&buffer[..n])),
                        }
                    }
                });
            }
            let terminal_id = random_id("t");
            state.terminals.lock().unwrap().insert(
                terminal_id.clone(),
                Terminal {
                    input: Mutex::new(stdin),
                    child: Mutex::new(child),
                    output,
                },
            );
            audit(state, &session, &format!("terminal open {}", name));
            let mut out = Json::obj();
            out.set("id", Json::s(&terminal_id));
            respond_json(stream, 200, &out, &[]);
            return;
        }
        if parts.get(1) == Some(&"metrics") && parts.get(2).is_none() && req.method == "GET" {
            let Some(node) = state.repo.node(name) else {
                respond_json(stream, 404, &error_json("node not found"), &[]);
                return;
            };
            let address = node.get("address").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let output = Command::new("ssh")
                .args([
                    "-o",
                    "BatchMode=yes",
                    "-o",
                    "ConnectTimeout=3",
                    &format!("root@{}", address),
                    "cat /proc/loadavg; free -m | head -n 2; uptime",
                ])
                .output();
            let mut out = Json::obj();
            match output {
                Ok(result) if result.status.success() => {
                    out.set("ok", Json::b(true));
                    out.set("output", Json::s(&String::from_utf8_lossy(&result.stdout)));
                }
                Ok(result) => {
                    out.set("ok", Json::b(false));
                    out.set("output", Json::s(&String::from_utf8_lossy(&result.stderr)));
                }
                Err(e) => {
                    out.set("ok", Json::b(false));
                    out.set("output", Json::s(&format!("ssh: {}", e)));
                }
            }
            respond_json(stream, 200, &out, &[]);
            return;
        }
        if parts.get(1) == Some(&"promote") && req.method == "POST" {
            let Some(node) = state.repo.node(name) else {
                respond_json(stream, 404, &error_json("node not found"), &[]);
                return;
            };
            let system = node.get("system").and_then(|v| v.as_str()).unwrap_or("x86_64-linux");
            let address = node.get("address").and_then(|v| v.as_str()).unwrap_or("10.44.0.1");
            let _ = stage(&state.repo, state, &sid, &format!("nodes/{}/host.nix", name), Some(node_host_nix(name, "master", system, address)));
            let _ = stage(&state.repo, state, &sid, &format!("nodes/{}/base-imports.nix", name), Some(node_base_imports_nix(name, "master")));
            audit(state, &session, &format!("promote {}", name));
            respond_json(stream, 200, &state.repo.scan(), &[]);
            return;
        }
        if parts.get(1) == Some(&"edit") && req.method == "POST" {
            let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
            let Some(node) = state.repo.node(name) else {
                respond_json(stream, 404, &error_json("node not found"), &[]);
                return;
            };
            let role = body.get("role").and_then(|v| v.as_str()).unwrap_or_else(|| node.get("role").and_then(|v| v.as_str()).unwrap_or("node"));
            let system = body.get("system").and_then(|v| v.as_str()).unwrap_or_else(|| node.get("system").and_then(|v| v.as_str()).unwrap_or("x86_64-linux"));
            let address = body.get("address").and_then(|v| v.as_str()).unwrap_or_else(|| node.get("address").and_then(|v| v.as_str()).unwrap_or("10.44.0.10"));
            let entry = body.get("entry").and_then(|v| v.as_bool()).unwrap_or_else(|| node.get("entry").and_then(|v| v.as_bool()).unwrap_or(false));
            let dns_enable = body.get("dnsEnable").and_then(|v| v.as_bool()).unwrap_or_else(|| node.get("dnsEnable").and_then(|v| v.as_bool()).unwrap_or(false));
            let proxy_enable = body.get("proxyEnable").and_then(|v| v.as_bool()).unwrap_or_else(|| node.get("proxyEnable").and_then(|v| v.as_bool()).unwrap_or(false));
            let peers_json = body
                .get("peers")
                .cloned()
                .or_else(|| node.get("peers").cloned())
                .unwrap_or_else(Json::arr);
            let peers: Vec<(String, String, Vec<String>)> = peers_json
                .as_arr()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter_map(|peer| {
                    let public_key = peer.get("publicKey").and_then(|v| v.as_str())?.to_string();
                    let endpoint = peer.get("endpoint").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let allowed_ips = peer.get("allowedIPs").map(|v| v.str_list()).unwrap_or_default();
                    Some((public_key, endpoint, allowed_ips))
                })
                .collect();
            let gerbil_expr = body
                .get("gerbilPackageExpr")
                .and_then(|v| v.as_str())
                .or_else(|| node.get("gerbilPackageExpr").and_then(|v| v.as_str()))
                .unwrap_or("");
            let age_recipient = body
                .get("ageRecipient")
                .and_then(|v| v.as_str())
                .or_else(|| node.get("ageRecipient").and_then(|v| v.as_str()))
                .unwrap_or("");
            let _ = stage(&state.repo, state, &sid, &format!("nodes/{}/host.nix", name), Some(node_host_nix_full(name, role, system, address, entry, dns_enable, proxy_enable, &peers, gerbil_expr, age_recipient)));
            let _ = stage(&state.repo, state, &sid, &format!("nodes/{}/base-imports.nix", name), Some(node_base_imports_nix(name, role)));
            respond_json(stream, 200, &state.repo.scan(), &[]);
            return;
        }
    }

    if path == "/api/users" && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if name.is_empty() { respond_json(stream, 400, &error_json("name required"), &[]); return; }
        let description = body.get("description").and_then(|v| v.as_str()).unwrap_or(name);
        let groups = body.get("groups").map(|v| v.str_list()).unwrap_or_else(|| vec!["wheel".to_string()]);
        let keys = body.get("keys").map(|v| v.str_list()).unwrap_or_default();
        let shell = body.get("shell").and_then(|v| v.as_str()).unwrap_or("bash");
        let age_recipient = body.get("ageRecipient").and_then(|v| v.as_str()).unwrap_or("");
        let _ = stage(&state.repo, state, &sid, &format!("users/{}.nix", name), Some(user_nix(name, description, &groups, &keys, shell, age_recipient)));
        audit(state, &session, &format!("stage user {}", name));
        respond_json(stream, 200, &state.repo.scan(), &[]);
        return;
    }

    if path == "/api/shares" && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if name.is_empty() { respond_json(stream, 400, &error_json("name required"), &[]); return; }
        let shared_path = body.get("path").and_then(|v| v.as_str()).unwrap_or("/srv/share");
        let clients = body.get("clients").map(|v| v.str_list()).unwrap_or_default();
        let clustered = body.get("clustered").and_then(|v| v.as_bool()).unwrap_or(false);
        let _ = stage(&state.repo, state, &sid, &format!("shares/{}.nix", name), Some(share_nix(name, shared_path, &clients, clustered)));
        audit(state, &session, &format!("stage share {}", name));
        respond_json(stream, 200, &state.repo.scan(), &[]);
        return;
    }

    if path == "/api/services" && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if name.is_empty() { respond_json(stream, 400, &error_json("name required"), &[]); return; }
        let kind = body.get("kind").and_then(|v| v.as_str()).unwrap_or("nixos");
        let image = body.get("image").and_then(|v| v.as_str()).unwrap_or("");
        let body_text = body.get("body").and_then(|v| v.as_str()).unwrap_or("");
        let _ = stage(&state.repo, state, &sid, &format!("services/{}.nix", name), Some(service_nix(name, kind, image, body_text)));
        audit(state, &session, &format!("stage service {}", name));
        respond_json(stream, 200, &state.repo.scan(), &[]);
        return;
    }

    if let Some(rest) = path.strip_prefix("/api/users/") {
        if req.method == "DELETE" && !rest.is_empty() {
            let _ = stage(&state.repo, state, &sid, &format!("users/{}.nix", rest), None);
            respond_json(stream, 200, &state.repo.scan(), &[]);
            return;
        }
    }
    if let Some(rest) = path.strip_prefix("/api/shares/") {
        if req.method == "DELETE" && !rest.is_empty() {
            let _ = stage(&state.repo, state, &sid, &format!("shares/{}.nix", rest), None);
            respond_json(stream, 200, &state.repo.scan(), &[]);
            return;
        }
    }
    if let Some(rest) = path.strip_prefix("/api/services/") {
        if req.method == "DELETE" && !rest.is_empty() {
            let _ = stage(&state.repo, state, &sid, &format!("services/{}.nix", rest), None);
            respond_json(stream, 200, &state.repo.scan(), &[]);
            return;
        }
    }

    if path == "/api/links" && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let clusters = body.get("clusters").cloned().unwrap_or_else(Json::arr);
        let firewall = body.get("firewall").cloned().unwrap_or_else(Json::arr);
        let links = links_json(&clusters, &firewall);
        let _ = stage(&state.repo, state, &sid, "cluster/links.json", Some(dump(&links)));
        audit(state, &session, "stage links");
        respond_json(stream, 200, &state.repo.scan(), &[]);
        return;
    }

    if path == "/api/networking" && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let domain = body.get("domain").and_then(|v| v.as_str()).unwrap_or("cluster.local");
        let port = body.get("port").and_then(|v| v.as_f64()).unwrap_or(51820.0) as i64;
        let enabled = body.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
        let current = state.repo.read("modules/pages/05-networking.nix").unwrap_or_default();
        let updated = update_networking_page(&current, domain, port, enabled);
        let _ = stage(&state.repo, state, &sid, "modules/pages/05-networking.nix", Some(updated));
        audit(state, &session, "stage networking");
        respond_json(stream, 200, &state.repo.scan(), &[]);
        return;
    }

    if path == "/api/secrets" && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let plaintext = body.get("plaintext").and_then(|v| v.as_str()).unwrap_or("");
        if name.is_empty() || plaintext.is_empty() {
            respond_json(stream, 400, &error_json("name and plaintext required"), &[]);
            return;
        }
        let mut payload = Json::obj();
        payload.set("name", Json::s(name));
        payload.set("plaintext", Json::s(plaintext));
        match worker_command(state, &session, &["secret".to_string()], Some(&dump(&payload))) {
            Ok(result) if result.get("ok").and_then(|v| v.as_bool()) == Some(true) => {
                let content = result.get("content").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let _ = stage(&state.repo, state, &sid, &format!("secrets/{}.yaml", name), Some(content));
                audit(state, &session, &format!("stage secret {}", name));
                respond_json(stream, 200, &state.repo.scan(), &[]);
            }
            Ok(result) => respond_json(stream, 400, &result, &[]),
            Err(e) => respond_json(stream, 500, &error_json(&e), &[]),
        }
        return;
    }

    if path == "/api/terminal" && req.method == "GET" {
        let scan = state.repo.scan();
        let mut out = Json::obj();
        out.set("nodes", scan.get("nodes").cloned().unwrap_or_else(Json::obj));
        respond_json(stream, 200, &out, &[]);
        return;
    }

    if let Some(rest) = path.strip_prefix("/api/terminal/") {
        let parts: Vec<&str> = rest.split('/').collect();
        let id = parts.first().copied().unwrap_or("");
        if parts.get(1) == Some(&"input") && req.method == "POST" {
            let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
            let data = body.get("data").and_then(|v| v.as_str()).unwrap_or("");
            let terminals = state.terminals.lock().unwrap();
            if let Some(terminal) = terminals.get(id) {
                if let Ok(mut stdin) = terminal.input.lock() {
                    if stdin.write_all(data.as_bytes()).is_ok() {
                        let _ = stdin.flush();
                        respond_json(stream, 200, &ok_json(), &[]);
                        return;
                    }
                }
            }
            respond_json(stream, 404, &error_json("terminal not found"), &[]);
            return;
        }
        if parts.get(1) == Some(&"output") && req.method == "GET" {
            let terminals = state.terminals.lock().unwrap();
            if let Some(terminal) = terminals.get(id) {
                let output = terminal.output.lock().unwrap().clone();
                let mut out = Json::obj();
                out.set("output", Json::s(&output));
                respond_json(stream, 200, &out, &[]);
                return;
            }
            respond_json(stream, 404, &error_json("terminal not found"), &[]);
            return;
        }
        if parts.get(1) == Some(&"close") && req.method == "POST" {
            let mut terminals = state.terminals.lock().unwrap();
            if let Some(terminal) = terminals.remove(id) {
                if let Ok(mut child) = terminal.child.lock() {
                    let _ = child.kill();
                }
                respond_json(stream, 200, &ok_json(), &[]);
                return;
            }
            respond_json(stream, 404, &error_json("terminal not found"), &[]);
            return;
        }
    }

    if path.starts_with("/api/jobs/") && path.ends_with("/confirm") && req.method == "POST" {
        let id_text = path.trim_start_matches("/api/jobs/").trim_end_matches("/confirm");
        let id = id_text.parse::<f64>().unwrap_or(-1.0);
        let mut found = false;
        {
            let mut jobs = state.jobs.lock().unwrap();
            for job in jobs.iter_mut() {
                if job.get("id").and_then(|v| v.as_f64()) == Some(id) {
                    job.set("confirmed", Json::b(true));
                    job.set("status", Json::s("confirmed"));
                    found = true;
                }
            }
        }
        if !found {
            respond_json(stream, 404, &error_json("job not found"), &[]);
            return;
        }
        save_jobs(state);
        audit(state, &session, &format!("confirm job {}", id_text));
        respond_json(stream, 200, &ok_json(), &[]);
        return;
    }

    if path == "/api/jobs" && req.method == "GET" {
        let jobs = state.jobs.lock().unwrap().clone();
        respond_json(stream, 200, &Json::Arr(jobs), &[]);
        return;
    }

    if (path == "/api/jobs" || path == "/api/terminal") && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let kind = body
            .get("kind")
            .and_then(|v| v.as_str())
            .map(|v| v.to_string())
            .unwrap_or_else(|| if path == "/api/terminal" { "terminal".to_string() } else { String::new() });
        let node_name = body.get("node").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let command = body.get("command").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let job_id = {
            let mut counter = state.next_job.lock().unwrap();
            *counter += 1;
            *counter
        };
        let address = if node_name.is_empty() {
            String::new()
        } else {
            state.repo.node(&node_name).and_then(|node| node.get("address").and_then(|v| v.as_str()).map(|v| v.to_string())).unwrap_or_default()
        };
        let state_clone = Arc::clone(state);
        let session_clone = session.clone();
        let kind_clone = kind.clone();
        let node_clone = node_name.clone();
        let mut job = Json::obj();
        job.set("id", Json::n(job_id as f64));
        job.set("kind", Json::s(&kind));
        job.set("node", Json::s(&node_name));
        job.set("status", Json::s("queued"));
        job.set("output", Json::s(""));
        job.set("time", Json::s(&now_text()));
        state.jobs.lock().unwrap().push(job);
        save_jobs(state);
        push_event(state, {
            let mut ev = Json::obj();
            ev.set("type", Json::s("job"));
            ev.set("id", Json::n(job_id as f64));
            ev.set("kind", Json::s(&kind));
            ev.set("status", Json::s("queued"));
            ev
        });
        audit(state, &session, &format!("job {} {}", kind, node_name));
        thread::spawn(move || {
            let _queue_guard = state_clone.job_lock.lock().unwrap();
            {
                let mut jobs = state_clone.jobs.lock().unwrap();
                for job in jobs.iter_mut() {
                    if job.get("id").and_then(|v| v.as_f64()) == Some(job_id as f64) {
                        job.set("status", Json::s("running"));
                    }
                }
            }
            save_jobs(&state_clone);
            push_event(&state_clone, {
                let mut ev = Json::obj();
                ev.set("type", Json::s("job"));
                ev.set("id", Json::n(job_id as f64));
                ev.set("kind", Json::s(&kind_clone));
                ev.set("status", Json::s("running"));
                ev
            });
            let (program, args) = match kind_clone.as_str() {
                "push" | "update" => (
                    "bash".to_string(),
                    vec![
                        "-lc".to_string(),
                        format!(
                            "OJUNY_CLUSTER_FLAKE_PATH='{}' bash scripts/cluster-deploy.sh push '{}'",
                            state_clone.cfg.flake.to_string_lossy(),
                            node_clone
                        ),
                    ],
                ),
                "iso" => (
                    "nix".to_string(),
                    vec![
                        "--extra-experimental-features".to_string(),
                        "nix-command flakes".to_string(),
                        "build".to_string(),
                        ".#packages.x86_64-linux.cluster-deploy-iso".to_string(),
                    ],
                ),
                "reboot" => (
                    "ssh".to_string(),
                    vec![
                        "-o".to_string(),
                        "BatchMode=yes".to_string(),
                        "-o".to_string(),
                        "ConnectTimeout=5".to_string(),
                        format!("root@{}", address),
                        "reboot".to_string(),
                    ],
                ),
                "terminal" => (
                    "ssh".to_string(),
                    vec![
                        "-o".to_string(),
                        "BatchMode=yes".to_string(),
                        "-o".to_string(),
                        "ConnectTimeout=5".to_string(),
                        format!("root@{}", address),
                        command.clone(),
                    ],
                ),
                "command" => ("bash".to_string(), vec!["-lc".to_string(), command.clone()]),
                _ => ("bash".to_string(), vec!["-lc".to_string(), command.clone()]),
            };
            let mut payload = Json::obj();
            payload.set("program", Json::s(&program));
            payload.set("args", Json::Arr(args.into_iter().map(Json::Str).collect()));
            payload.set("cwd", Json::s(&state_clone.cfg.flake.to_string_lossy()));
            let result = worker_command(&state_clone, &session_clone, &["exec".to_string()], Some(&dump(&payload)));
            let output = match result {
                Ok(value) => {
                    let stdout = value.get("stdout").and_then(|v| v.as_str()).unwrap_or("");
                    let stderr = value.get("stderr").and_then(|v| v.as_str()).unwrap_or("");
                    let ok = value.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                    (ok, format!("{}{}", stdout, stderr))
                }
                Err(e) => (false, e),
            };
            let mut jobs = state_clone.jobs.lock().unwrap();
            for job in jobs.iter_mut() {
                if job.get("id").and_then(|v| v.as_f64()) == Some(job_id as f64) {
                    job.set("status", Json::s(if output.0 { "succeeded" } else { "failed" }));
                    job.set("output", Json::s(&output.1));
                }
            }
            drop(jobs);
            save_jobs(&state_clone);
            push_event(&state_clone, {
                let mut ev = Json::obj();
                ev.set("type", Json::s("job"));
                ev.set("id", Json::n(job_id as f64));
                ev.set("kind", Json::s(&kind_clone));
                ev.set("status", Json::s(if output.0 { "succeeded" } else { "failed" }));
                ev
            });
        });
        respond_json(stream, 200, &ok_json(), &[]);
        return;
    }

    if path == "/api/events" && req.method == "GET" {
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\r\n";
        let _ = stream.write_all(head.as_bytes());
        let mut last = 0usize;
        let mut last_signature = frontend_signature(&state.cfg.frontend_dir);
        loop {
            let events = state.events.lock().unwrap().clone();
            for event in events.iter().skip(last) {
                let line = format!("data: {}\n\n", dump(event));
                if stream.write_all(line.as_bytes()).is_err() {
                    return;
                }
            }
            last = events.len();
            let signature = frontend_signature(&state.cfg.frontend_dir);
            if signature != last_signature {
                last_signature = signature;
                let line = "data: {\"type\":\"frontend-reload\"}\n\n";
                if stream.write_all(line.as_bytes()).is_err() {
                    return;
                }
            }
            let _ = stream.flush();
            thread::sleep(Duration::from_millis(1000));
        }
    }

    if path == "/api/secrets/recipients" && req.method == "POST" {
        let scan = state.repo.scan();
        let mut recipients: Vec<String> = Vec::new();
        if let Some(nodes) = scan.get("nodes").and_then(|v| v.as_obj()) {
            for node in nodes.values() {
                if let Some(key) = node.get("ageRecipient").and_then(|v| v.as_str()) {
                    if !key.trim().is_empty() {
                        recipients.push(key.trim().to_string());
                    }
                }
            }
        }
        if let Some(users) = scan.get("users").and_then(|v| v.as_obj()) {
            for user in users.values() {
                if let Some(key) = user.get("ageRecipient").and_then(|v| v.as_str()) {
                    if !key.trim().is_empty() {
                        recipients.push(key.trim().to_string());
                    }
                }
            }
        }
        recipients.sort();
        recipients.dedup();
        if recipients.is_empty() {
            respond_json(stream, 400, &error_json("no age recipients configured on nodes or users"), &[]);
            return;
        }
        let content = format!(
            "creation_rules:\n  - path_regex: '^secrets/.*\\\\.yaml$'\n    age: >-\n{}\n",
            recipients
                .iter()
                .map(|key| format!("      {}", key))
                .collect::<Vec<_>>()
                .join(",\n")
        );
        let _ = stage(&state.repo, state, &sid, ".sops.yaml", Some(content));
        audit(state, &session, &format!("stage sops recipients ({})", recipients.len()));
        let mut out = Json::obj();
        out.set("ok", Json::b(true));
        out.set("recipients", Json::Arr(recipients.into_iter().map(Json::Str).collect()));
        respond_json(stream, 200, &out, &[]);
        return;
    }

    if path == "/api/secrets/config" && req.method == "GET" {
        let mut out = Json::obj();
        out.set("content", Json::s(&state.repo.read(".sops.yaml").unwrap_or_default()));
        respond_json(stream, 200, &out, &[]);
        return;
    }

    if path == "/api/secrets/config" && req.method == "POST" {
        let body = parse(&req.body).unwrap_or_else(|_| Json::obj());
        let content = body.get("content").and_then(|v| v.as_str()).unwrap_or("");
        let _ = stage(&state.repo, state, &sid, ".sops.yaml", Some(content.to_string()));
        audit(state, &session, "stage sops config");
        respond_json(stream, 200, &ok_json(), &[]);
        return;
    }

    if path == "/api/secrets" && req.method == "GET" {
        let scan = state.repo.scan();
        let secrets = scan.get("secrets").cloned().unwrap_or_else(Json::arr);
        respond_json(stream, 200, &secrets, &[]);
        return;
    }

    if path == "/api/nodes/<name>/terminal" {
        // handled by /api/jobs
    }

    respond_json(stream, 404, &error_json("not found"), &[]);
}

fn lsp_write(stdin: &mut std::process::ChildStdin, value: &Json) -> std::io::Result<()> {
    let body = dump(value);
    write!(stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    stdin.flush()
}

fn lsp_read(reader: &mut BufReader<std::process::ChildStdout>) -> Option<Json> {
    let mut length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
            length = rest.trim().parse().ok()?;
        }
    }
    let mut buffer = vec![0u8; length];
    reader.read_exact(&mut buffer).ok()?;
    parse(&String::from_utf8_lossy(&buffer)).ok()
}

fn nixd_diagnostics(root: &Path, rel_path: &str, content: &str) -> Result<Json, String> {
    let uri = format!("file://{}/{}", root.display(), rel_path.trim_start_matches('/'));
    let mut child = Command::new("timeout")
        .args(["8", "nixd"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("nixd: {}", e))?;
    let mut stdin = child.stdin.take().ok_or("nixd stdin unavailable")?;
    let stdout = child.stdout.take().ok_or("nixd stdout unavailable")?;
    let mut reader = BufReader::new(stdout);
    let mut params = Json::obj();
    params.set("processId", Json::Null);
    params.set("rootUri", Json::s(&format!("file://{}", root.display())));
    params.set("capabilities", Json::obj());
    let mut initialize = Json::obj();
    initialize.set("jsonrpc", Json::s("2.0"));
    initialize.set("id", Json::n(1.0));
    initialize.set("method", Json::s("initialize"));
    initialize.set("params", params);
    lsp_write(&mut stdin, &initialize).map_err(|e| e.to_string())?;
    loop {
        let message = lsp_read(&mut reader).ok_or("nixd closed before initialize response")?;
        if message.get("id").and_then(|v| v.as_f64()) == Some(1.0) {
            break;
        }
    }
    let mut initialized = Json::obj();
    initialized.set("jsonrpc", Json::s("2.0"));
    initialized.set("method", Json::s("initialized"));
    initialized.set("params", Json::obj());
    lsp_write(&mut stdin, &initialized).map_err(|e| e.to_string())?;
    let mut text_document = Json::obj();
    text_document.set("uri", Json::s(&uri));
    text_document.set("languageId", Json::s("nix"));
    text_document.set("version", Json::n(1.0));
    text_document.set("text", Json::s(content));
    let mut open_params = Json::obj();
    open_params.set("textDocument", text_document);
    let mut did_open = Json::obj();
    did_open.set("jsonrpc", Json::s("2.0"));
    did_open.set("method", Json::s("textDocument/didOpen"));
    did_open.set("params", open_params);
    lsp_write(&mut stdin, &did_open).map_err(|e| e.to_string())?;
    let deadline = SystemTime::now() + Duration::from_secs(7);
    let result = loop {
        if SystemTime::now() > deadline {
            break Err("nixd diagnostics timeout".to_string());
        }
        let Some(message) = lsp_read(&mut reader) else {
            break Err("nixd closed".to_string());
        };
        if message.get("method").and_then(|v| v.as_str()) == Some("textDocument/publishDiagnostics") {
            if let Some(params) = message.get("params") {
                if params.get("uri").and_then(|v| v.as_str()) == Some(uri.as_str()) {
                    break Ok(params.get("diagnostics").cloned().unwrap_or_else(Json::arr));
                }
            }
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn command_stdout(program: &str, args: &[&str]) -> Option<String> {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|text| !text.is_empty())
}

fn parse_args() -> (String, Vec<String>) {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "worker" {
        let code = worker_main(&args[2..]);
        std::process::exit(code);
    }
    let mode = if args.len() > 1 { args[1].clone() } else { "run".to_string() };
    (mode, args[2..].to_vec())
}

fn main() {
    let (mode, args) = parse_args();
    let mut flake = PathBuf::from(std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let mut bind = if mode == "service" { "0.0.0.0".to_string() } else { "127.0.0.1".to_string() };
    let mut port: u16 = 8787;
    let mut token = String::new();
    let mut pam_service = "ojuny-cluster".to_string();
    let mut state_dir = PathBuf::from("/var/lib/ojuny-cluster/ui");
    let mut selected_node = String::new();
    let mut open_browser = true;
    let mut frontend_dir = std::env::var_os("OJUNY_CLUSTER_FRONTEND_DIR").map(PathBuf::from);
    let mut theme_file = std::env::var_os("OJUNY_CLUSTER_THEME_FILE").map(PathBuf::from);
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let next = args.get(i + 1).cloned().unwrap_or_default();
        match arg.as_str() {
            "--flake" | "--flake-path" => { flake = PathBuf::from(&next); i += 2; }
            "--bind" => { bind = next; i += 2; }
            "--port" => { port = next.parse().unwrap_or(8787); i += 2; }
            "--token" => { token = next; i += 2; }
            "--pam-service" => { pam_service = next; i += 2; }
            "--state-dir" => { state_dir = PathBuf::from(&next); i += 2; }
            "--node" => { selected_node = next; i += 2; }
            "--frontend-dir" => { frontend_dir = Some(PathBuf::from(&next)); i += 2; }
            "--theme-file" => { theme_file = Some(PathBuf::from(&next)); i += 2; }
            "--no-open" => { open_browser = false; i += 1; }
            _ => { i += 1; }
        }
    }
    if token.is_empty() {
        token = random_id("token-");
    }
    let repo = match Repo::new(&flake) {
        Ok(repo) => repo,
        Err(e) => {
            eprintln!("ojuny-cluster-gui: {}", e);
            std::process::exit(1);
        }
    };
    if frontend_dir.is_none() && mode == "run" {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(cwd) = std::env::current_dir() {
            let mut dir = cwd.clone();
            loop {
                candidates.push(dir.join("gui").join("frontend"));
                match dir.parent() {
                    Some(parent) => dir = parent.to_path_buf(),
                    None => break,
                }
            }
        }
        let mut dir = repo.root.clone();
        loop {
            candidates.push(dir.join("gui").join("frontend"));
            match dir.parent() {
                Some(parent) => dir = parent.to_path_buf(),
                None => break,
            }
        }
        for candidate in candidates {
            if candidate.join("app.js").is_file() && candidate.join("index.html").is_file() {
                frontend_dir = Some(candidate);
                break;
            }
        }
    }
    if mode == "run" {
        match &frontend_dir {
            Some(dir) => println!("ojuny-cluster-gui: live frontend {}", dir.display()),
            None => println!("ojuny-cluster-gui: embedded frontend"),
        }
    }
    let cfg = Config {
        mode: mode.clone(),
        flake: repo.root.clone(),
        bind: bind.clone(),
        port,
        token: token.clone(),
        pam_service,
        state_dir,
        selected_node,
        frontend_dir,
        theme_file,
    };
    let _ = fs::create_dir_all(&cfg.state_dir);
    let mut loaded_jobs = fs::read_to_string(cfg.state_dir.join("jobs.json"))
        .ok()
        .and_then(|text| parse(&text).ok())
        .and_then(|value| value.as_arr().cloned())
        .unwrap_or_default();
    for job in loaded_jobs.iter_mut() {
        if job.get("status").and_then(|v| v.as_str()) == Some("running") {
            job.set("status", Json::s("interrupted"));
        }
    }
    let next_job = loaded_jobs
        .iter()
        .filter_map(|job| job.get("id").and_then(|v| v.as_f64()))
        .fold(0.0, f64::max) as u64;
    let loaded_provisions = fs::read_to_string(cfg.state_dir.join("provisions.json"))
        .ok()
        .and_then(|text| parse(&text).ok())
        .and_then(|value| value.as_arr().cloned())
        .unwrap_or_default();
    let state = Arc::new(AppState {
        cfg,
        repo,
        sessions: Mutex::new(HashMap::new()),
        staged: Mutex::new(HashMap::new()),
        jobs: Mutex::new(loaded_jobs),
        events: Mutex::new(Vec::new()),
        next_job: Mutex::new(next_job),
        login_failures: Mutex::new(HashMap::new()),
        job_lock: Mutex::new(()),
        terminals: Mutex::new(HashMap::new()),
        provisions: Mutex::new(loaded_provisions),
    });
    let listener = match TcpListener::bind((bind.as_str(), port)) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("ojuny-cluster-gui: bind {}:{}: {}", bind, port, e);
            std::process::exit(1);
        }
    };
    let address = listener.local_addr().map(|a| a.to_string()).unwrap_or_else(|_| format!("{}:{}", bind, port));
    let browser_url = format!("http://{}/?token={}", address, token);
    if mode == "run" {
        println!("ojuny-cluster-gui: editing {} at {}", state.cfg.flake.display(), browser_url);
    } else {
        println!("ojuny-cluster-gui: serving {} at http://{}", state.cfg.flake.display(), address);
    }
    let _ = std::io::stdout().flush();
    if mode == "run"
        && open_browser
        && (std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some())
    {
        let opened = Command::new("xdg-open")
            .arg(&browser_url)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if opened.is_err() {
            let _ = Command::new("gio")
                .args(["open", &browser_url])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }
    for incoming in listener.incoming() {
        let mut stream = match incoming {
            Ok(stream) => stream,
            Err(_) => continue,
        };
        let state = Arc::clone(&state);
        thread::spawn(move || {
            if let Some(req) = read_request(&mut stream) {
                handle_request(&state, &mut stream, req);
            }
        });
    }
}
