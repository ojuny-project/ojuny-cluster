use nix_web_gui_engine::session::SettingsSession;

fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|value| value.as_str()) != Some("scan") {
        println!("{{\"ok\":false,\"error\":\"usage: scan <root>\"}}");
        return;
    }
    let root = args.get(2).cloned().unwrap_or_else(|| ".".to_string());
    match SettingsSession::open(&root) {
        Ok(session) => {
            let hosts = session.hosts();
            let host_json = hosts
                .iter()
                .map(|host| format!("\"{}\"", escape(host)))
                .collect::<Vec<_>>()
                .join(",");
            println!(
                "{{\"ok\":true,\"menus\":{},\"records\":{},\"hosts\":[{}]}}",
                session.menus().len(),
                session.records().count(),
                host_json
            );
        }
        Err(error) => println!("{{\"ok\":false,\"error\":\"{}\"}}", escape(&error)),
    }
}
