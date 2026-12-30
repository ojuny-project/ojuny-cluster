use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const DELETE_SENTINEL: &str = "\u{0}DELETE";

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

impl Json {
    pub fn obj() -> Json {
        Json::Obj(BTreeMap::new())
    }
    pub fn arr() -> Json {
        Json::Arr(Vec::new())
    }
    pub fn s(value: &str) -> Json {
        Json::Str(value.to_string())
    }
    pub fn b(value: bool) -> Json {
        Json::Bool(value)
    }
    pub fn n(value: f64) -> Json {
        Json::Num(value)
    }
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(map) => map.get(key),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(value) => Some(value),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(value) => Some(*value),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Arr(value) => Some(value),
            _ => None,
        }
    }
    pub fn as_obj(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Json::Obj(value) => Some(value),
            _ => None,
        }
    }
    pub fn set(&mut self, key: &str, value: Json) {
        if let Json::Obj(map) = self {
            map.insert(key.to_string(), value);
        }
    }
    pub fn push(&mut self, value: Json) {
        if let Json::Arr(list) = self {
            list.push(value);
        }
    }
    pub fn str_list(&self) -> Vec<String> {
        self.as_arr()
            .map(|list| list.iter().filter_map(|item| item.as_str().map(|v| v.to_string())).collect())
            .unwrap_or_default()
    }
}

pub fn parse(input: &str) -> Result<Json, String> {
    let mut parser = Parser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    parser.ws();
    let value = parser.value()?;
    parser.ws();
    if parser.pos != parser.bytes.len() {
        return Err("trailing JSON data".to_string());
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b' ' | b'\n' | b'\r' | b'\t') {
            self.pos += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.peek() {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => self.string().map(Json::Str),
            Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)),
            Some(b'n') => self.literal("null", Json::Null),
            Some(c) if c == b'-' || c.is_ascii_digit() => self.number(),
            _ => Err(format!("invalid JSON at byte {}", self.pos)),
        }
    }
    fn literal(&mut self, text: &str, value: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(text.as_bytes()) {
            self.pos += text.len();
            Ok(value)
        } else {
            Err(format!("invalid literal at byte {}", self.pos))
        }
    }
    fn string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err("expected string".to_string());
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.pos += 1;
            match c {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.peek().ok_or("unterminated escape")?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err("invalid unicode escape".to_string());
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).unwrap_or("0000");
                            let code = u32::from_str_radix(hex, 16).unwrap_or(0);
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
                            self.pos += 4;
                        }
                        _ => return Err("invalid escape".to_string()),
                    }
                }
                _ => out.push(c as char),
            }
        }
        Err("unterminated string".to_string())
    }
    fn number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.' | b'e' | b'E') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap_or("");
        text.parse::<f64>()
            .map(Json::Num)
            .map_err(|_| format!("invalid number {}", text))
    }
    fn array(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut out = Vec::new();
        self.ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Arr(out));
        }
        loop {
            out.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Arr(out));
                }
                _ => return Err("expected , or ]".to_string()),
            }
        }
    }
    fn object(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut out = BTreeMap::new();
        self.ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Obj(out));
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            if self.peek() != Some(b':') {
                return Err("expected :".to_string());
            }
            self.pos += 1;
            let value = self.value()?;
            out.insert(key, value);
            self.ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(out));
                }
                _ => return Err("expected , or }".to_string()),
            }
        }
    }
}

pub fn dump(value: &Json) -> String {
    match value {
        Json::Null => "null".to_string(),
        Json::Bool(b) => if *b { "true".to_string() } else { "false".to_string() },
        Json::Num(n) => {
            if n.fract() == 0.0 {
                format!("{}", *n as i64)
            } else {
                format!("{}", n)
            }
        }
        Json::Str(s) => format!("\"{}\"", escape(s)),
        Json::Arr(items) => format!(
            "[{}]",
            items.iter().map(dump).collect::<Vec<_>>().join(",")
        ),
        Json::Obj(map) => {
            let mut parts = Vec::new();
            for (key, value) in map {
                parts.push(format!("\"{}\":{}", escape(key), dump(value)));
            }
            format!("{{{}}}", parts.join(","))
        }
    }
}

fn escape(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 32 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub struct Repo {
    pub root: PathBuf,
}

impl Repo {
    pub fn new(root: &Path) -> Result<Self, String> {
        let canonical = fs::canonicalize(root).map_err(|e| format!("cannot open flake path {}: {}", root.display(), e))?;
        let text = canonical.to_string_lossy();
        if text.starts_with("/nix/store") {
            return Err("refusing to use a Nix store path; pass a writable working tree".to_string());
        }
        if !canonical.is_dir() {
            return Err(format!("{} is not a directory", canonical.display()));
        }
        Ok(Repo { root: canonical })
    }

    pub fn read(&self, rel: &str) -> Result<String, String> {
        let path = self.resolve(rel)?;
        fs::read_to_string(&path).map_err(|e| format!("{}: {}", rel, e))
    }

    pub fn resolve(&self, rel: &str) -> Result<PathBuf, String> {
        if rel.starts_with('/') || rel.split('/').any(|part| part == "..") {
            return Err(format!("invalid path {}", rel));
        }
        Ok(self.root.join(rel))
    }

    fn list_nix(&self, rel: &str) -> Vec<String> {
        let dir = self.root.join(rel);
        let mut names = Vec::new();
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(".nix") && !name.starts_with('_') && entry.path().is_file() {
                    names.push(name.trim_end_matches(".nix").to_string());
                }
            }
        }
        names.sort();
        names
    }

    fn dir_files(&self, rel: &str, suffix: &str) -> Vec<String> {
        let dir = self.root.join(rel);
        let mut names = Vec::new();
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(suffix) && !name.starts_with('_') && entry.path().is_file() {
                    names.push(name);
                }
            }
        }
        names.sort();
        names
    }

    pub fn scan(&self) -> Json {
        let mut root = Json::obj();
        root.set("flakePath", Json::s(&self.root.to_string_lossy()));
        let mut nodes = Json::obj();
        for name in self.list_dirs("nodes") {
            if let Some(info) = self.node(&name) {
                nodes.set(&name, info);
            }
        }
        root.set("nodes", nodes);

        let mut users = Json::obj();
        for name in self.list_nix("users") {
            let content = self.read(&format!("users/{}.nix", name)).unwrap_or_default();
            let mut item = Json::obj();
            item.set("content", Json::s(&content));
            item.set("description", Json::s(&extract_string(&content, "description").unwrap_or_default()));
            item.set("ageRecipient", Json::s(&extract_string(&content, "ageRecipient =").unwrap_or_default()));
            users.set(&name, item);
        }
        root.set("users", users);

        let mut services = Json::obj();
        for name in self.list_nix("services") {
            let content = self.read(&format!("services/{}.nix", name)).unwrap_or_default();
            let mut item = Json::obj();
            item.set("kind", Json::s(&extract_string(&content, "kind").unwrap_or_else(|| "nixos".to_string())));
            item.set("image", Json::s(&extract_string(&content, "image").unwrap_or_default()));
            let mut ports = Json::arr();
            for port in extract_numbers(&content, "port") {
                ports.push(Json::n(port as f64));
            }
            item.set("ports", ports);
            item.set("content", Json::s(&content));
            services.set(&name, item);
        }
        root.set("services", services);

        let mut shares = Json::obj();
        for name in self.list_nix("shares") {
            let content = self.read(&format!("shares/{}.nix", name)).unwrap_or_default();
            let mut item = Json::obj();
            item.set("path", Json::s(&extract_string(&content, "path").unwrap_or_default()));
            item.set("clustered", Json::b(content.contains("clustered = true")));
            item.set("content", Json::s(&content));
            shares.set(&name, item);
        }
        root.set("shares", shares);

        let links = self.read("cluster/links.json")
            .ok()
            .and_then(|text| parse(&text).ok())
            .unwrap_or_else(|| {
                let mut links = Json::obj();
                links.set("clusters", Json::arr());
                links.set("firewall", Json::arr());
                links
            });
        root.set("links", links);
        let mut secrets = Json::arr();
        let mut secret_files = Json::obj();
        for file in self.dir_files("secrets", ".yaml").into_iter().chain(self.dir_files("secrets", ".yml")) {
            secrets.push(Json::s(&file));
            secret_files.set(&file, Json::s(&self.read(&format!("secrets/{}", file)).unwrap_or_default()));
        }
        root.set("secrets", secrets);
        root.set("secretFiles", secret_files);
        root.set("sopsConfig", Json::s(&self.read(".sops.yaml").unwrap_or_default()));

        let networking = self.read("modules/pages/05-networking.nix").unwrap_or_default();
        let mut net = Json::obj();
        net.set("domain", Json::s(&extract_string(&networking, "ojuny.cluster.domain").unwrap_or_else(|| "cluster.local".to_string())));
        net.set("enabled", Json::b(!networking.contains("ojuny.cluster.overlay.enable = false")));
        net.set("overlayPort", Json::n(extract_string(&networking, "ojuny.cluster.overlay.port").and_then(|v| v.parse::<f64>().ok()).unwrap_or(51820.0)));
        root.set("networking", net);
        root.set("staged", Json::arr());
        root
    }

    fn list_dirs(&self, rel: &str) -> Vec<String> {
        let dir = self.root.join(rel);
        let mut names = Vec::new();
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if !name.starts_with('.') {
                        names.push(name);
                    }
                }
            }
        }
        names.sort();
        names
    }

    pub fn node(&self, name: &str) -> Option<Json> {
        let host = self.read(&format!("nodes/{}/host.nix", name)).ok()?;
        let imports = self.read(&format!("nodes/{}/imports.nix", name)).unwrap_or_default();
        let mut node = Json::obj();
        node.set("name", Json::s(name));
        node.set("hostname", Json::s(&extract_string(&host, "hostname =").unwrap_or_else(|| name.to_string())));
        node.set("role", Json::s(&extract_string(&host, "role =").unwrap_or_else(|| "node".to_string())));
        node.set("address", Json::s(&extract_string(&host, "address =").unwrap_or_default()));
        node.set("system", Json::s(&extract_string(&host, "system =").unwrap_or_else(|| "x86_64-linux".to_string())));
        node.set("entry", Json::b(host.contains("ojuny.cluster.overlay.entry = true")));
        node.set("dnsEnable", Json::b(host.contains("ojuny.cluster.overlay.dnsEnable = true")));
        node.set("proxyEnable", Json::b(host.contains("ojuny.cluster.overlay.proxyEnable = true")));
        node.set("peers", extract_peers(&host));
        node.set("gerbilPackageExpr", Json::s(&extract_raw_assignment(&host, "ojuny.cluster.overlay.gerbilPackage =").unwrap_or_default()));
        node.set("ageRecipient", Json::s(&extract_in_node_block(&host, name, "ageRecipient =").unwrap_or_default()));
        node.set("components", Json::Arr(string_list_after(&imports, &format!("cluster.nodeComponents.{} =", name)).into_iter().map(Json::Str).collect()));
        node.set("files", Json::Arr(["host.nix", "hardware.nix", "base-imports.nix", "imports.nix"].iter().map(|f| Json::s(f)).collect()));
        let mut raw = Json::obj();
        for file in ["host.nix", "hardware.nix", "base-imports.nix", "imports.nix"] {
            raw.set(file, Json::s(&self.read(&format!("nodes/{}/{}", name, file)).unwrap_or_default()));
        }
        node.set("raw", raw);
        Some(node)
    }
}

fn extract_string(text: &str, key: &str) -> Option<String> {
    let idx = text.find(key)?;
    let rest = &text[idx + key.len()..];
    let start = rest.find('"')?;
    let after = &rest[start + 1..];
    let mut out = String::new();
    let mut chars = after.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            c => out.push(c),
        }
    }
    None
}

fn extract_in_node_block(text: &str, name: &str, key: &str) -> Option<String> {
    let marker = format!("cluster.nodes.{} =", name);
    let idx = text.find(&marker)?;
    let rest = &text[idx..];
    let end = rest.find("};").unwrap_or(rest.len());
    extract_string(&rest[..end], key)
}

fn extract_raw_assignment(text: &str, key: &str) -> Option<String> {
    let idx = text.find(key)?;
    let rest = &text[idx + key.len()..];
    let end = rest.find(';')?;
    Some(rest[..end].trim().to_string())
}

fn extract_peers(text: &str) -> Json {
    let mut out = Json::arr();
    let Some(idx) = text.find("ojuny.cluster.overlay.peers = [") else {
        return out;
    };
    let rest = &text[idx + "ojuny.cluster.overlay.peers = [".len()..];
    let Some(end) = rest.find(']') else {
        return out;
    };
    let block = &rest[..end];
    for part in block.split('{').skip(1) {
        let piece = part.split('}').next().unwrap_or("");
        if let Some(public_key) = extract_string(piece, "publicKey =") {
            let endpoint = extract_string(piece, "endpoint =").unwrap_or_default();
            let allowed_ips = string_list_after(piece, "allowedIPs =");
            let mut peer = Json::obj();
            peer.set("publicKey", Json::Str(public_key));
            peer.set("endpoint", Json::Str(endpoint));
            peer.set("allowedIPs", Json::Arr(allowed_ips.into_iter().map(Json::Str).collect()));
            out.push(peer);
        }
    }
    out
}

fn extract_numbers(text: &str, key: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(idx) = rest.find(key) {
        let after = &rest[idx + key.len()..];
        let after = after.trim_start().trim_start_matches('=').trim_start();
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(value) = digits.parse::<i64>() {
            out.push(value);
        }
        rest = &after[digits.len()..];
    }
    out
}

fn string_list_after(text: &str, key: &str) -> Vec<String> {
    let cleaned = text
        .lines()
        .map(|line| match line.find('#') {
            Some(idx) => &line[..idx],
            None => line,
        })
        .collect::<Vec<_>>()
        .join("\n");
    let Some(idx) = cleaned.find(key) else {
        return Vec::new();
    };
    let rest = &cleaned[idx + key.len()..];
    let Some(start) = rest.find('[') else {
        return Vec::new();
    };
    let Some(end) = rest[start..].find(']') else {
        return Vec::new();
    };
    let block = &rest[start + 1..start + end];
    let mut out = Vec::new();
    let mut in_string = false;
    let mut current = String::new();
    for ch in block.chars() {
        if ch == '"' {
            if in_string {
                out.push(current.clone());
                current.clear();
                in_string = false;
            } else {
                in_string = true;
            }
        } else if in_string {
            current.push(ch);
        }
    }
    out
}

pub fn validate_nix(text: &str) -> Result<(), String> {
    let chars: Vec<char> = text.chars().collect();
    let mut stack: Vec<char> = Vec::new();
    let mut i = 0;
    let mut block_comment = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if block_comment > 0 {
            if c == '/' && next == Some('*') {
                block_comment += 1;
                i += 2;
                continue;
            }
            if c == '*' && next == Some('/') {
                block_comment -= 1;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if c == '/' && next == Some('*') {
            block_comment = 1;
            i += 2;
            continue;
        }
        if c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '"' {
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i += 2;
                    continue;
                }
                if chars[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if c == '\'' && next == Some('\'') {
            i += 2;
            while i + 1 < chars.len() {
                if chars[i] == '\'' && chars[i + 1] == '\'' {
                    if chars.get(i + 2) == Some(&'\'') {
                        i += 3;
                        continue;
                    }
                    if chars.get(i + 2) == Some(&'$') || chars.get(i + 2) == Some(&'\\') {
                        i += 3;
                        continue;
                    }
                    i += 2;
                    break;
                }
                i += 1;
            }
            continue;
        }
        match c {
            '{' | '[' | '(' => stack.push(c),
            '}' | ']' | ')' => {
                let open = match c {
                    '}' => '{',
                    ']' => '[',
                    _ => '(',
                };
                if stack.pop() != Some(open) {
                    return Err("unbalanced brackets".to_string());
                }
            }
            _ => {}
        }
        i += 1;
    }
    if block_comment > 0 {
        return Err("unterminated block comment".to_string());
    }
    if !stack.is_empty() {
        return Err("unterminated bracket".to_string());
    }
    Ok(())
}

pub fn save_staged(root: &Path, files: &BTreeMap<String, String>) -> Result<Vec<String>, String> {
    for (rel, content) in files {
        if rel.starts_with('/') || rel.split('/').any(|part| part == "..") {
            return Err(format!("invalid path {}", rel));
        }
        if content == DELETE_SENTINEL {
            continue;
        }
        if rel.ends_with(".nix") {
            validate_nix(content).map_err(|e| format!("{}: {}", rel, e))?;
        }
        if rel.ends_with(".json") {
            parse(content).map_err(|e| format!("{}: {}", rel, e))?;
        }
    }

    let mut temps: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    for (rel, content) in files {
        if content == DELETE_SENTINEL {
            continue;
        }
        let target = root.join(rel);
        let parent = target.parent().ok_or_else(|| format!("invalid path {}", rel))?;
        fs::create_dir_all(parent).map_err(|e| format!("{}: {}", rel, e))?;
        let tmp = parent.join(format!(".ojuny-tmp-{}", rel.replace('/', "_")));
        fs::write(&tmp, content).map_err(|e| format!("{}: {}", rel, e))?;
        if rel.ends_with(".nix") {
            if let Ok(output) = Command::new("nix-instantiate").arg("--parse").arg(&tmp).output() {
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let lower = stderr.to_lowercase();
                    let syntax_error = lower.contains("syntax")
                        || lower.contains("unexpected")
                        || lower.contains("expecting")
                        || lower.contains("parse error");
                    if syntax_error {
                        let _ = fs::remove_file(&tmp);
                        return Err(format!("{}: {}", rel, stderr.trim()));
                    }
                }
            }
        }
        temps.push((tmp, target, rel.clone()));
    }

    let mut backups: Vec<(PathBuf, Option<String>)> = Vec::new();
    for (rel, _) in files {
        let path = root.join(rel);
        let previous = fs::read_to_string(&path).ok();
        backups.push((path, previous));
    }
    for (tmp, target, rel) in &temps {
        fs::rename(tmp, target).map_err(|e| format!("{}: {}", rel, e))?;
    }
    for (rel, content) in files {
        if content == DELETE_SENTINEL {
            let path = root.join(rel);
            if path.exists() {
                fs::remove_file(&path).map_err(|e| format!("{}: {}", rel, e))?;
            }
        }
    }
    match evaluate_flake(root) {
        Ok(()) => {}
        Err(error) => {
            for (path, previous) in backups {
                match previous {
                    Some(content) => {
                        let _ = fs::write(&path, content);
                    }
                    None => {
                        let _ = fs::remove_file(&path);
                    }
                }
            }
            return Err(format!("flake evaluation failed: {}", error));
        }
    }
    Ok(files.keys().filter(|rel| files.get(*rel).map(|v| v != DELETE_SENTINEL).unwrap_or(false)).cloned().collect())
}

pub fn evaluate_flake(root: &Path) -> Result<(), String> {
    let target = format!("path:{}#nixosConfigurations", root.to_string_lossy());
    let output = match Command::new("nix")
        .args([
            "--extra-experimental-features",
            "nix-command flakes",
            "eval",
            "--json",
            "--no-write-lock-file",
            &target,
            "--apply",
            "builtins.mapAttrs (_: c: c.config.system.stateVersion)",
        ])
        .output()
    {
        Ok(output) => output,
        Err(_) => return Ok(()),
    };
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let lower = stderr.to_lowercase();
    let environment_failure = lower.contains("creating directory")
        || lower.contains("permission denied")
        || lower.contains("cannot create")
        || lower.contains("database is locked")
        || lower.contains("no such file or directory")
        || lower.contains("could not resolve")
        || lower.contains("unable to download")
        || lower.contains("failed to open archive");
    if environment_failure || !stderr.contains("error:") {
        Ok(())
    } else {
        Err(stderr.trim().to_string())
    }
}

pub fn read_optional(root: &Path, rel: &str) -> String {
    fs::read_to_string(root.join(rel)).unwrap_or_default()
}

pub fn diff_text(path: &str, old: &str, new: &str) -> String {
    if old == new {
        return String::new();
    }
    if new == DELETE_SENTINEL {
        return format!("--- {}\n+++ deleted\n(- removed file)", path);
    }
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let mut out = format!("--- {}\n+++ {}\n", path, path);
    for line in &old_lines {
        if !new_lines.contains(line) {
            out.push_str(&format!("-{}\n", line));
        }
    }
    for line in &new_lines {
        if !old_lines.contains(line) {
            out.push_str(&format!("+{}\n", line));
        }
    }
    out
}

pub fn node_number(name: &str) -> Option<u8> {
    let rest = name.strip_prefix("node-")?;
    if rest.len() != 2 || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let number: u8 = rest.parse().ok()?;
    if number == 0 { None } else { Some(number) }
}

pub fn lowest_node_name(existing: &[String]) -> String {
    for number in 1..=99u8 {
        let candidate = format!("node-{:02}", number);
        if !existing.iter().any(|name| name == &candidate) {
            return candidate;
        }
    }
    "node-99".to_string()
}

pub fn node_host_nix(name: &str, role: &str, system: &str, address: &str) -> String {
    let master = role == "master";
    node_host_nix_opts(name, role, system, address, master, master, master)
}

pub fn node_host_nix_opts(
    name: &str,
    role: &str,
    system: &str,
    address: &str,
    entry: bool,
    dns_enable: bool,
    proxy_enable: bool,
) -> String {
    node_host_nix_full(name, role, system, address, entry, dns_enable, proxy_enable, &[], "", "")
}

pub fn node_host_nix_full(
    name: &str,
    role: &str,
    system: &str,
    address: &str,
    entry: bool,
    dns_enable: bool,
    proxy_enable: bool,
    peers: &[(String, String, Vec<String>)],
    gerbil_expr: &str,
    age_recipient: &str,
) -> String {
    let entry = if entry { "true" } else { "false" };
    let dns_enable = if dns_enable { "true" } else { "false" };
    let proxy_enable = if proxy_enable { "true" } else { "false" };
    let peers_nix = if peers.is_empty() {
        "[ ]".to_string()
    } else {
        let items = peers
            .iter()
            .map(|(public_key, endpoint, allowed_ips)| {
                let allowed = allowed_ips
                    .iter()
                    .map(|ip| format!("\"{}\"", ip))
                    .collect::<Vec<_>>()
                    .join(" ");
                format!(
                    "        {{ publicKey = \"{}\"; endpoint = \"{}\"; allowedIPs = [ {} ]; }}\n",
                    public_key, endpoint, allowed
                )
            })
            .collect::<String>();
        format!("[\n{}      ]", items)
    };
    let gerbil_line = if gerbil_expr.trim().is_empty() {
        String::new()
    } else {
        format!("      ojuny.cluster.overlay.gerbilPackage = {};\n", gerbil_expr.trim())
    };
    format!(r#"{{ self, inputs, ... }}:
let
  hostname = "{name}";
  system = "{system}";
  address = "{address}";
in
{{
  cluster.nodes.{name} = {{
    inherit hostname system address;
    role = "{role}";
    ageRecipient = "{age_recipient}";
  }};

  flake.modules.nixos.{name}-host =
    {{ lib, pkgs, ... }}:
    {{
      networking.hostName = lib.mkForce hostname;
      system.stateVersion = "26.11";
      ojuny.cluster.hostname = hostname;
      ojuny.cluster.role = "{role}";
      ojuny.cluster.overlay.address = address;
      ojuny.cluster.overlay.entry = {entry};
      ojuny.cluster.overlay.dnsEnable = {dns_enable};
      ojuny.cluster.overlay.proxyEnable = {proxy_enable};
      ojuny.cluster.overlay.peers = {peers_nix};
{gerbil_line}      ojuny.cluster.masters = [ ];
      ojuny.cluster.nodeAddresses = {{
        ${{hostname}} = address;
      }};
      ojuny.cluster.ui.enable = {entry};
      ojuny.cluster.replication.leader = if "{role}" == "master" then hostname else "";
    }};

  flake.nixosConfigurations.{name} = inputs.nixpkgs.lib.nixosSystem {{
    inherit system;
    modules = [
      self.modules.nixos.{name}-host
      self.modules.nixos.{name}-hardware
      self.modules.nixos.{name}-base-imports
      self.modules.nixos.{name}-imports
    ];
  }};
}}
"#)
}

pub fn node_hardware_nix(name: &str) -> String {
    format!(r#"# Generated hardware for {name}. Put disko.devices here too when disko is imported.
{{ self, ... }}:
{{
  flake.modules.nixos.{name}-hardware =
    {{ ... }}:
    {{
      fileSystems."/" = {{
        device = "/dev/sda1";
        fsType = "ext4";
      }};
      boot.loader.grub.enable = true;
      boot.loader.grub.devices = [ "/dev/sda" ];
    }};
}}
"#)
}

pub fn node_hardware_nix_with_raw(name: &str, raw: &str) -> String {
    if raw.trim().is_empty() {
        return node_hardware_nix(name);
    }
    format!(
        r#"# Generated hardware for {name}. Put disko.devices here too when disko is imported.
{{ self, ... }}:
{{
  flake.modules.nixos.{name}-hardware =
    {{ ... }}:
    {{
      imports = [
        (
{raw}
        )
      ];
      boot.loader.grub.enable = true;
      boot.loader.grub.devices = [ "/dev/sda" ];
    }};
}}
"#
    )
}

pub fn node_base_imports_nix(name: &str, role: &str) -> String {
    let role_module = if role == "master" { "cluster-master" } else { "cluster-node" };
    format!(r#"{{ self, ... }}:
{{
  flake.modules.nixos.{name}-base-imports =
    {{ ... }}:
    {{
      imports = [
        self.modules.nixos.host-imports
        self.modules.nixos.{role_module}
      ];
    }};
}}
"#)
}

pub fn node_imports_nix(name: &str, components: &[String]) -> String {
    let items = components
        .iter()
        .map(|item| format!("    \"{}\"", item))
        .collect::<Vec<_>>()
        .join("\n");
    format!(r#"{{ self, ... }}:
{{
  cluster.nodeComponents.{name} = [
{items}
  ];

  flake.modules.nixos.{name}-imports =
    {{ ... }}:
    {{
      imports = self.lib.cluster.componentModules "{name}";
    }};
}}
"#)
}

pub fn set_node_components(content: &str, name: &str, components: &[String]) -> String {
    let key = format!("cluster.nodeComponents.{} =", name);
    let Some(idx) = content.find(&key) else {
        return node_imports_nix(name, components);
    };
    let rest = &content[idx..];
    let Some(open) = rest.find('[') else {
        return content.to_string();
    };
    let new_block = if components.is_empty() {
        "[\n  ]".to_string()
    } else {
        let items = components
            .iter()
            .map(|item| format!("    \"{}\"", item))
            .collect::<Vec<_>>()
            .join("\n");
        format!("[\n{}\n  ]", items)
    };
    let end = open + rest[open..].find(']').unwrap_or(rest.len());
    format!("{}{}{}{}", &content[..idx], &rest[..open], new_block, &rest[end + 1..])
}

pub fn replace_first_assignment(content: &str, key: &str, value: &str) -> String {
    let needle = format!("{} =", key);
    let Some(idx) = content.find(&needle) else {
        return content.to_string();
    };
    let after = &content[idx + needle.len()..];
    let Some(quote) = after.find('"') else {
        return content.to_string();
    };
    let value_start = idx + needle.len() + quote;
    let rest = &content[value_start..];
    if let Some(end_quote) = rest[1..].find('"') {
        let value_end = value_start + 1 + end_quote + 1;
        return format!("{}{}{}", &content[..value_start], value, &content[value_end..]);
    }
    content.to_string()
}

pub fn update_networking_page(content: &str, domain: &str, port: i64, enabled: bool) -> String {
    let mut out = replace_first_assignment(content, "ojuny.cluster.domain", &format!("\"{}\"", domain));
    out = replace_first_assignment(&out, "ojuny.cluster.overlay.port", &port.to_string());
    if !enabled {
        out = out.replace("ojuny.cluster.overlay.enable = true;", "ojuny.cluster.overlay.enable = false;");
    } else {
        out = out.replace("ojuny.cluster.overlay.enable = false;", "ojuny.cluster.overlay.enable = true;");
    }
    out
}

pub fn user_nix(name: &str, description: &str, groups: &[String], keys: &[String], shell: &str, age_recipient: &str) -> String {
    let groups_nix = groups.iter().map(|g| format!("\"{}\"", g)).collect::<Vec<_>>().join(" ");
    let keys_nix = keys.iter().map(|k| format!("            \"{}\"\n", k)).collect::<Vec<_>>().join("");
    let shell_line = if shell.is_empty() || shell == "bash" {
        String::new()
    } else {
        format!("            shell = pkgs.{};\n", shell)
    };
    format!(r#"{{ self, ... }}:
{{
  cluster.users.{name} = {{
    ageRecipient = "{age_recipient}";
  }};

  flake.modules.nixos.user-{name} =
    {{ pkgs, ... }}:
    {{
      users.users.{name} = {{
        isNormalUser = true;
        description = "{description}";
        extraGroups = [ {groups_nix} ];
        openssh.authorizedKeys.keys = [
{keys_nix}        ];
{shell_line}      }};
    }};
}}
"#)
}

pub fn share_nix(name: &str, path: &str, clients: &[String], clustered: bool) -> String {
    let clients_nix = clients.iter().map(|c| format!("\"{}\"", c)).collect::<Vec<_>>().join(" ");
    format!(r#"{{ self, ... }}:
{{
  cluster.shares.{name} = {{
    path = "{path}";
    clients = [ {clients_nix} ];
    clustered = {clustered};
  }};

  flake.modules.nixos.share-{name} =
    {{ config, lib, ... }}:
    {{
      services.nfs.server.enable = true;
      services.nfs.server.exports = ''
        {path} *
      '';
    }};
}}
"#)
}

pub fn service_nix(name: &str, kind: &str, image: &str, body: &str) -> String {
    let image_line = if kind == "docker" && !image.is_empty() {
        format!("    image = \"{}\";\n", image)
    } else {
        String::new()
    };
    let module_body = if body.trim().is_empty() {
        match kind {
            "docker" => String::new(),
            _ => "      systemd.services.example = { description = \"service\"; };".to_string(),
        }
    } else {
        body.to_string()
    };
    format!(r#"{{ self, ... }}:
{{
  cluster.services.{name} = {{
    kind = "{kind}";
{image_line}    ports = [
      {{ name = "http"; port = 8080; protocol = "tcp"; }}
    ];
  }};

  flake.modules.nixos.service-{name} =
    {{ config, lib, pkgs, ... }}:
    {{
{module_body}
    }};
}}
"#)
}

pub fn links_json(clusters: &Json, firewall: &Json) -> Json {
    let mut out = Json::obj();
    out.set("clusters", clusters.clone());
    out.set("firewall", firewall.clone());
    out
}

pub fn validate_repo_parse(path: &Path) -> Result<(), String> {
    if let Ok(output) = Command::new("nix-instantiate").arg("--parse").arg(path).output() {
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
    }
    Ok(())
}
