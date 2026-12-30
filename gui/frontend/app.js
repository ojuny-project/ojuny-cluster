const app = document.getElementById("app");
const modal = document.getElementById("modal");

const state = {
  session: null,
  cluster: null,
  staged: [],
  view: "cluster",
  selectedNode: null,
  jobs: [],
  tool: "select",
  events: null,
  terminal: null,
  terminalTimer: null,
};

const views = ["cluster", "nodes", "users", "shares", "services", "secrets", "networking"];

async function applyTheme() {
  try {
    const theme = await fetch("/api/theme").then((response) => response.json());
    for (const key of [
      "base00", "base01", "base02", "base03", "base04", "base05", "base06", "base07",
      "base08", "base09", "base0A", "base0B", "base0C", "base0D", "base0E", "base0F",
    ]) {
      if (theme[key]) document.documentElement.style.setProperty(`--${key}`, theme[key]);
    }
  } catch {}
}

function esc(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

async function api(path, options = {}) {
  const headers = { ...(options.headers || {}) };
  if (options.body !== undefined && !headers["Content-Type"]) {
    headers["Content-Type"] = "application/json";
  }
  if (state.session?.csrf) {
    headers["X-CSRF-Token"] = state.session.csrf;
  }
  const response = await fetch(path, {
    method: options.method || "GET",
    headers,
    body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
  });
  const text = await response.text();
  let data = null;
  try { data = text ? JSON.parse(text) : null; } catch { data = text; }
  if (response.status === 401) {
    state.session = null;
    renderLogin();
    throw new Error("authentication required");
  }
  if (!response.ok) {
    throw new Error(data?.error || `request failed (${response.status})`);
  }
  return data;
}

function toast(message) {
  const box = document.createElement("div");
  box.className = "panel";
  box.style.cssText = "position:fixed;right:14px;bottom:14px;z-index:20;max-width:420px";
  box.textContent = message;
  document.body.appendChild(box);
  setTimeout(() => box.remove(), 4500);
}

function openModal(title, html) {
  modal.innerHTML = `<div class="modal-box"><div class="row"><strong>${esc(title)}</strong><span style="flex:1"></span><button id="modal-close">Close</button></div>${html}</div>`;
  modal.classList.remove("hidden");
  document.getElementById("modal-close").onclick = closeModal;
}

function closeModal() {
  modal.classList.add("hidden");
  modal.innerHTML = "";
}

function renderLogin() {
  const params = new URLSearchParams(location.search);
  const token = params.get("token") || "";
  const mode = state.mode || "run";
  app.innerHTML = `
    <div class="panel login">
      <div class="brand">Ojuny Cluster</div>
      <p class="muted">${mode === "run" ? "Run mode token login" : "PAM account login"}</p>
      <div class="field"><label>${mode === "run" ? "Token" : "Username"}</label><input id="login-user" value="${mode === "run" ? esc(token) : ""}" /></div>
      ${mode === "run" ? "" : `<div class="field"><label>Password</label><input id="login-pass" type="password" /></div>`}
      <button class="primary" id="login-submit">Sign in</button>
    </div>`;
  document.getElementById("login-submit").onclick = async () => {
    try {
      const body = mode === "run"
        ? { token: document.getElementById("login-user").value.trim() }
        : { username: document.getElementById("login-user").value.trim(), password: document.getElementById("login-pass").value };
      const session = await api("/api/session", { method: "POST", body });
      state.session = session;
      if (session.selectedNode) state.selectedNode = session.selectedNode;
      history.replaceState({}, "", "/");
      state.jobs = await api("/api/jobs");
      await refresh();
      startEvents();
    } catch (error) {
      toast(error.message);
    }
  };
}

async function refresh() {
  state.cluster = await api("/api/cluster");
  state.staged = state.cluster.staged || [];
  if (state.selectedNode && !state.cluster.nodes[state.selectedNode]) {
    state.selectedNode = null;
  }
  render();
}

function startEvents() {
  if (state.events) state.events.close();
  state.events = new EventSource("/api/events");
  state.events.onmessage = async (event) => {
    try {
      const data = JSON.parse(event.data);
      if (data.type === "frontend-reload") {
        location.reload();
        return;
      }
      if (data.type === "save" || data.type === "provision") {
        await refresh();
      } else {
        state.jobs = await api("/api/jobs");
        render();
      }
    } catch {}
  };
}

async function stageFile(path, content) {
  await api("/api/stage", { method: "POST", body: { path, content } });
  await refresh();
  toast(`Staged ${path}`);
}

async function deleteFile(path) {
  await api("/api/stage", { method: "POST", body: { path, content: null } });
  await refresh();
  toast(`Staged delete ${path}`);
}

function renderTopbar() {
  return `
    <div class="topbar">
      <span class="brand">Ojuny Cluster</span>
      <div class="tabs">
        ${views.map((view) => `<button data-view="${view}" class="${state.view === view ? "active" : ""}">${view}</button>`).join("")}
      </div>
      <span class="spacer"></span>
      <span class="muted">${esc(state.session?.user || "")} · ${esc(state.cluster?.flakePath || "")}</span>
      <button id="diff-button">Diff (${state.staged.length})</button>
      <button class="primary" id="save-button">Save</button>
      <button id="discard-button">Discard</button>
      <button id="logout-button">Log out</button>
    </div>`;
}

function bindTopbar() {
  document.querySelectorAll("[data-view]").forEach((button) => {
    button.onclick = () => {
      state.view = button.dataset.view;
      render();
    };
  });
  document.getElementById("diff-button").onclick = showDiff;
  document.getElementById("save-button").onclick = saveChanges;
  document.getElementById("discard-button").onclick = discardChanges;
  document.getElementById("logout-button").onclick = logout;
}

async function showDiff() {
  const diff = await api("/api/diff");
  openModal("Staged changes", diff.length === 0
    ? "<p class='muted'>No staged changes.</p>"
    : diff.map((item) => `<h4>${esc(item.path)}</h4><pre>${esc(item.diff)}</pre>`).join(""));
}

async function saveChanges() {
  const diff = await api("/api/diff");
  if (diff.length === 0) {
    toast("Nothing staged");
    return;
  }
  openModal("Save staged changes", `
    ${diff.map((item) => `<h4>${esc(item.path)}</h4><pre>${esc(item.diff)}</pre>`).join("")}
    <button class="primary" id="confirm-save">Confirm save</button>`);
  document.getElementById("confirm-save").onclick = async () => {
    closeModal();
    try {
      await api("/api/save", { method: "POST", body: {} });
      await refresh();
      toast("Saved");
    } catch (error) {
      toast(`Save rejected: ${error.message}`);
    }
  };
}

async function discardChanges() {
  await api("/api/discard", { method: "POST", body: {} });
  await refresh();
}

async function logout() {
  await api("/api/session", { method: "DELETE" });
  state.session = null;
  if (state.events) state.events.close();
  renderLogin();
}

function componentChip(component, nodeName) {
  return `<span class="chip">${esc(component)}<button data-remove-component="${esc(component)}" data-node="${esc(nodeName)}">x</button></span>`;
}

function renderCluster() {
  const cluster = state.cluster;
  const nodes = Object.values(cluster.nodes || {});
  const palette = [
    ...Object.keys(cluster.users || {}).map((name) => `user-${name}`),
    ...Object.keys(cluster.services || {}).map((name) => `service-${name}`),
    ...Object.keys(cluster.shares || {}).map((name) => `share-${name}`),
  ];
  const links = cluster.links || { clusters: [], firewall: [] };
  const nodeNames = nodes.map((node) => node.name);
  return `
    <div class="row">
      <div class="panel col" style="max-width:240px">
        <strong>Components</strong>
        <div id="palette">
          ${palette.length ? palette.map((component) => `<div class="palette-item" draggable="true" data-component="${esc(component)}">${esc(component)}</div>`).join("") : "<p class='muted'>Add components in the users, services or shares views.</p>"}
        </div>
      </div>
      <div class="col">
        <div class="toolbox">
          <button data-tool="pan" class="${state.tool === "pan" ? "active" : ""}">Pan</button>
          <button data-tool="select" class="${state.tool === "select" ? "active" : ""}">Select</button>
          <button data-tool="connect" class="${state.tool === "connect" ? "active" : ""}">Connect</button>
        </div>
        <div class="grid" id="canvas" style="${state.tool === "pan" ? "cursor:grab;overflow:auto;max-height:70vh" : ""}">
          ${nodes.map((node) => `
            <div class="node" data-node="${esc(node.name)}">
              <h3>${esc(node.hostname)} <span class="muted">(${esc(node.role)})</span> ${node._up === undefined ? "" : node._up ? "<span class='status-ok'>up</span>" : "<span class='status-failed'>down</span>"}</h3>
              <div class="meta">${esc(node.address)} · ${esc(node.system)}</div>
              <div class="content-field" data-drop-node="${esc(node.name)}">
                ${(node.components || []).map((component) => componentChip(component, node.name)).join("") || "<span class='muted'>drop components here</span>"}
              </div>
            </div>`).join("")}
        </div>
      </div>
      <div class="panel col" style="max-width:300px">
        <strong>Connections</strong>
        <div class="field"><label>Cluster service</label>
          <select id="cluster-service">${Object.keys(cluster.services || {}).map((name) => `<option>service-${esc(name)}</option>`).join("")}</select>
        </div>
        <div class="field"><label>Nodes</label>
          ${nodeNames.map((name) => `<label><input type="checkbox" class="cluster-node" value="${esc(name)}" /> ${esc(name)}</label>`).join("<br/>")}
        </div>
        <button id="cluster-connect">Connect cluster</button>
        <hr style="border-color:var(--border)" />
        <div class="field"><label>Firewall source node</label><select id="fw-from">${nodeNames.map((name) => `<option>${esc(name)}</option>`).join("")}</select></div>
        <div class="field"><label>Firewall target node</label><select id="fw-to">${nodeNames.map((name) => `<option>${esc(name)}</option>`).join("")}</select></div>
        <div class="field"><label>Service / port name</label><input id="fw-service" value="service-${esc(Object.keys(cluster.services || {})[0] || "")}" /><input id="fw-port" value="http" /></div>
        <button id="fw-connect">Connect port</button>
        <h4>Clusters</h4>
        <pre>${esc(JSON.stringify(links.clusters || [], null, 2))}</pre>
        <h4>Firewall</h4>
        <pre>${esc(JSON.stringify(links.firewall || [], null, 2))}</pre>
      </div>
    </div>`;
}

function bindCluster() {
  document.querySelectorAll(".palette-item").forEach((item) => {
    item.ondragstart = (event) => event.dataTransfer.setData("text/plain", item.dataset.component);
  });
  document.querySelectorAll("[data-drop-node]").forEach((target) => {
    target.ondragover = (event) => event.preventDefault();
    target.ondrop = async (event) => {
      event.preventDefault();
      const component = event.dataTransfer.getData("text/plain");
      if (!component) return;
      const node = state.cluster.nodes[target.dataset.dropNode];
      const components = [...new Set([...(node.components || []), component])];
      await updateNodeComponents(node.name, components);
    };
  });
  document.querySelectorAll("[data-remove-component]").forEach((button) => {
    button.onclick = async () => {
      const node = state.cluster.nodes[button.dataset.node];
      const components = (node.components || []).filter((item) => item !== button.dataset.removeComponent);
      await updateNodeComponents(node.name, components);
    };
  });
  document.querySelectorAll("[data-tool]").forEach((button) => {
    button.onclick = () => { state.tool = button.dataset.tool; render(); };
  });
  const canvas = document.getElementById("canvas");
  if (canvas) {
    let panning = null;
    canvas.onmousedown = (event) => {
      if (state.tool !== "pan") return;
      panning = { x: event.clientX, y: event.clientY, left: canvas.scrollLeft, top: canvas.scrollTop };
      event.preventDefault();
    };
    canvas.onmousemove = (event) => {
      if (!panning) return;
      canvas.scrollLeft = panning.left - (event.clientX - panning.x);
      canvas.scrollTop = panning.top - (event.clientY - panning.y);
    };
    canvas.onmouseup = () => { panning = null; };
    canvas.onmouseleave = () => { panning = null; };
  }
  loadNodeStatuses();
  document.getElementById("cluster-connect").onclick = async () => {
    const service = document.getElementById("cluster-service").value;
    const nodes = [...document.querySelectorAll(".cluster-node:checked")].map((item) => item.value);
    if (!service || nodes.length === 0) return toast("Choose a service and at least one node");
    const links = structuredClone(state.cluster.links || { clusters: [], firewall: [] });
    const existing = links.clusters.find((item) => `service-${item.service}` === service);
    if (existing) existing.nodes = nodes;
    else links.clusters.push({ service: service.replace(/^service-/, ""), nodes });
    await saveLinks(links);
  };
  document.getElementById("fw-connect").onclick = async () => {
    const links = structuredClone(state.cluster.links || { clusters: [], firewall: [] });
    links.firewall.push({
      from: document.getElementById("fw-from").value,
      to: document.getElementById("fw-to").value,
      service: document.getElementById("fw-service").value.replace(/^service-/, ""),
      port: document.getElementById("fw-port").value,
    });
    await saveLinks(links);
  };
}

async function loadNodeStatuses() {
  let changed = false;
  for (const node of Object.values(state.cluster?.nodes || {})) {
    if (node._up !== undefined) continue;
    try {
      const status = await api(`/api/nodes/${encodeURIComponent(node.name)}/status`);
      node._up = status.up;
    } catch {
      node._up = false;
    }
    changed = true;
  }
  if (changed && (state.view === "cluster" || state.view === "nodes")) render();
}

async function updateNodeComponents(name, components) {
  await api(`/api/nodes/${encodeURIComponent(name)}/components`, { method: "POST", body: { components } });
  await refresh();
}

async function saveLinks(links) {
  await api("/api/links", { method: "POST", body: links });
  await refresh();
}

function renderNodes() {
  const nodes = Object.values(state.cluster.nodes || {});
  const jobs = state.jobs || [];
  const selected = state.selectedNode ? state.cluster.nodes[state.selectedNode] : null;
  return `
    <div class="row">
      <div class="panel col" style="max-width:320px">
        <strong>Nodes</strong>
        ${nodes.map((node) => `
          <div class="list-item">
            <a href="#" data-select-node="${esc(node.name)}">${esc(node.hostname)} <span class="muted">${esc(node.role)}</span></a>
            <span>${esc(node.address)}</span>
          </div>`).join("")}
        <hr style="border-color:var(--border)" />
        <div class="field"><label>New node (auto node-XX when name is empty)</label><input id="node-name" placeholder="node-02" /><input id="node-address" placeholder="10.44.0.20" /></div>
        <div class="field"><label>Role</label><select id="node-role"><option>node</option><option>master</option></select></div>
        <button id="node-create">Create node</button>
      </div>
      <div class="panel col">
        ${selected ? `
          <h3>${esc(selected.hostname)}</h3>
          <div class="field"><label>Address</label><input id="edit-address" value="${esc(selected.address)}" /></div>
          <div class="field"><label>Role</label><select id="edit-role"><option ${selected.role === "node" ? "selected" : ""}>node</option><option ${selected.role === "master" ? "selected" : ""}>master</option></select></div>
          <div class="field"><label>System</label><input id="edit-system" value="${esc(selected.system)}" /></div>
          <div class="field"><label>Overlay entry/exit <input type="checkbox" id="edit-entry" ${selected.entry ? "checked" : ""} /></label></div>
          <div class="field"><label>Overlay DNS <input type="checkbox" id="edit-dns" ${selected.dnsEnable ? "checked" : ""} /></label></div>
          <div class="field"><label>Overlay reverse proxy <input type="checkbox" id="edit-proxy" ${selected.proxyEnable ? "checked" : ""} /></label></div>
          <div class="field"><label>Gerbil package expression</label><input id="edit-gerbil" value="${esc(selected.gerbilPackageExpr || "")}" placeholder="e.g. pkgs.gerbil" /></div>
          <div class="field"><label>Overlay peers (one per line: publicKey|endpoint|allowedIPs comma list)</label><textarea id="edit-peers">${esc((selected.peers || []).map((peer) => `${peer.publicKey}|${peer.endpoint}|${(peer.allowedIPs || []).join(",")}`).join("\n"))}</textarea></div>
          <div class="field"><label>SOPS age recipient</label><input id="edit-age" value="${esc(selected.ageRecipient || "")}" placeholder="age1..." /></div>
          <div class="muted">Overlay address: ${esc(selected.address)} · role: ${esc(selected.role)} · components: ${(selected.components || []).length}</div>
          <div class="row">
            <button id="node-save">Save host details</button>
            <button id="node-promote">Promote to master</button>
            <button id="node-iso">Build deploytarget ISO</button>
            <button id="node-update">Push update</button>
            <button id="node-reboot">Reboot</button>
          </div>
          <h4>Components</h4>
          <div>${(selected.components || []).map((item) => `<span class="chip">${esc(item)}</span>`).join("") || "<span class='muted'>none</span>"}</div>
          <h4>Firewall status</h4>
          <pre>${esc(JSON.stringify((state.cluster.links?.firewall || []).filter((rule) => rule.to === selected.name), null, 2))}</pre>
          <h4>Performance</h4>
          <button id="node-metrics">Load metrics</button>
          <pre id="node-metrics-output">${esc(selected._metrics || "")}</pre>
          <h4>Interactive terminal</h4>
          <div class="row">
            <button id="terminal-open">Open SSH terminal</button>
            <button id="terminal-close">Close</button>
          </div>
          <pre id="terminal-output" style="min-height:120px">${esc(selected._termOutput || "")}</pre>
          <div class="row"><input id="terminal-input" class="col" placeholder="type command and press Enter" /><button id="terminal-send">Send</button></div>
          <h4>One-shot command</h4>
          <div class="row"><input id="terminal-command" class="col" placeholder="command to run over SSH" /><button id="terminal-run">Run</button></div>
        ` : "<p class='muted'>Select a node.</p>"}
        <h4>Jobs</h4>
        ${jobs.length ? jobs.slice().reverse().map((job) => `<div class="job"><strong>#${job.id} ${esc(job.kind)} ${esc(job.node)}</strong> <span class="${job.status === "failed" ? "status-failed" : "status-ok"}">${esc(job.status)}</span> <button data-confirm-job="${esc(job.id)}">Confirm</button><pre>${esc(job.output || "")}</pre></div>`).join("") : "<p class='muted'>No jobs.</p>"}
      </div>
    </div>`;
}

function bindNodes() {
  document.querySelectorAll("[data-select-node]").forEach((link) => {
    link.onclick = (event) => {
      event.preventDefault();
      state.selectedNode = link.dataset.selectNode;
      render();
    };
  });
  const create = document.getElementById("node-create");
  if (create) create.onclick = async () => {
    const name = document.getElementById("node-name").value.trim();
    const address = document.getElementById("node-address").value.trim() || "10.44.0.20";
    const role = document.getElementById("node-role").value;
    const result = await api("/api/nodes", { method: "POST", body: { name, role, address } });
    if (result.createdNode) toast(`Created ${result.createdNode}`);
    await refresh();
  };
  if (state.selectedNode) {
    const name = state.selectedNode;
    document.getElementById("node-save").onclick = async () => {
      await api(`/api/nodes/${encodeURIComponent(name)}/edit`, {
        method: "POST",
        body: {
          address: document.getElementById("edit-address").value.trim(),
          role: document.getElementById("edit-role").value,
          system: document.getElementById("edit-system").value.trim(),
          entry: document.getElementById("edit-entry").checked,
          dnsEnable: document.getElementById("edit-dns").checked,
          proxyEnable: document.getElementById("edit-proxy").checked,
          gerbilPackageExpr: document.getElementById("edit-gerbil").value.trim(),
          ageRecipient: document.getElementById("edit-age").value.trim(),
          peers: document.getElementById("edit-peers").value
            .split(/\n+/)
            .map((line) => line.trim())
            .filter(Boolean)
            .map((line) => {
              const [publicKey = "", endpoint = "", allowed = ""] = line.split("|");
              return {
                publicKey: publicKey.trim(),
                endpoint: endpoint.trim(),
                allowedIPs: allowed.split(",").map((value) => value.trim()).filter(Boolean),
              };
            })
            .filter((peer) => peer.publicKey),
        },
      });
      await refresh();
    };
    document.querySelectorAll("[data-confirm-job]").forEach((button) => {
      button.onclick = async () => {
        await api(`/api/jobs/${button.dataset.confirmJob}/confirm`, { method: "POST", body: {} });
        state.jobs = await api("/api/jobs");
        render();
      };
    });
    document.getElementById("node-promote").onclick = async () => {
      await api(`/api/nodes/${encodeURIComponent(name)}/promote`, { method: "POST", body: {} });
      await refresh();
    };
    const runJob = async (kind, command = "") => {
      await api("/api/jobs", { method: "POST", body: { kind, node: name, command } });
      state.jobs = await api("/api/jobs");
      render();
    };
    document.getElementById("node-metrics").onclick = async () => {
      const result = await api(`/api/nodes/${encodeURIComponent(name)}/metrics`);
      state.cluster.nodes[name]._metrics = result.output || "";
      render();
    };
    const stopTerminal = async () => {
      if (state.terminalTimer) clearInterval(state.terminalTimer);
      state.terminalTimer = null;
      if (state.terminal) {
        const id = state.terminal;
        state.terminal = null;
        try { await api(`/api/terminal/${id}/close`, { method: "POST", body: {} }); } catch {}
      }
    };
    document.getElementById("terminal-open").onclick = async () => {
      await stopTerminal();
      const result = await api(`/api/nodes/${encodeURIComponent(name)}/terminal/open`, { method: "POST", body: {} });
      state.terminal = result.id;
      state.cluster.nodes[name]._termOutput = "";
      state.terminalTimer = setInterval(async () => {
        if (!state.terminal) return;
        try {
          const out = await api(`/api/terminal/${state.terminal}/output`);
          const node = state.cluster.nodes[name];
          if (node) node._termOutput = out.output || "";
          const pre = document.getElementById("terminal-output");
          if (pre && node) pre.textContent = node._termOutput;
        } catch {}
      }, 600);
      toast("Terminal opened");
    };
    document.getElementById("terminal-close").onclick = stopTerminal;
    const sendTerminal = async () => {
      if (!state.terminal) return toast("Open a terminal first");
      const input = document.getElementById("terminal-input");
      await api(`/api/terminal/${state.terminal}/input`, { method: "POST", body: { data: input.value + "\n" } });
      input.value = "";
    };
    document.getElementById("terminal-send").onclick = sendTerminal;
    document.getElementById("terminal-input").onkeydown = (event) => {
      if (event.key === "Enter") sendTerminal();
    };
    document.getElementById("node-iso").onclick = () => runJob("iso");
    document.getElementById("node-update").onclick = () => runJob("push");
    document.getElementById("node-reboot").onclick = () => runJob("reboot");
    document.getElementById("terminal-run").onclick = () => {
      const command = document.getElementById("terminal-command").value.trim();
      if (command) runJob("terminal", command);
    };
  }
}

function rawEditor(path, content) {
  openModal(`Raw Nix: ${path}`, `
    <div class="field"><textarea id="raw-content" spellcheck="false" style="min-height:55vh">${esc(content)}</textarea></div>
    <div id="raw-status" class="muted">syntax check pending</div>
    <button class="primary" id="raw-save">Stage changes</button>`);
  let area = document.getElementById("raw-content");
  const status = document.getElementById("raw-status");
  let cm = null;
  const value = () => (cm ? cm.getValue() : area.value);
  let timer = null;
  let marked = [];
  const setMarks = (diagnostics) => {
    if (!cm) return;
    for (const line of marked) cm.removeLineClass(line, "background", "cm-lsp-error");
    marked = [];
    for (const diagnostic of diagnostics) {
      const start = diagnostic.range?.start?.line;
      if (typeof start === "number") {
        const line = Math.max(0, Math.min(start, cm.lineCount() - 1));
        cm.addLineClass(line, "background", "cm-lsp-error");
        marked.push(line);
      }
    }
  };
  const check = () => {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      try {
        const result = await api("/api/nix/diagnostics", {
          method: "POST",
          body: { path, content: value() },
        });
        if (result.ok) {
          const diagnostics = result.diagnostics || [];
          setMarks(diagnostics);
          if (diagnostics.length === 0) {
            status.textContent = "nixd: ok";
            status.className = "muted";
          } else {
            status.textContent = "nixd: " + diagnostics
              .map((d) => `${(d.range?.start?.line ?? 0) + 1}:${(d.range?.start?.character ?? 0) + 1} ${d.message}`)
              .join(" | ");
            status.className = "status-failed";
          }
          return;
        }
        const fallback = await api("/api/nix/check", { method: "POST", body: { content: value() } });
        status.textContent = fallback.ok ? "syntax: ok" : `syntax: ${fallback.error}`;
        status.className = fallback.ok ? "muted" : "status-failed";
      } catch (error) {
        status.textContent = error.message;
      }
    }, 300);
  };
  if (window.CodeMirror) {
    if (!window.CodeMirror.modes?.nix) {
      window.CodeMirror.defineMode("nix", () => ({
        token(stream) {
          if (stream.eatSpace()) return null;
          if (stream.match(/^#.*/)) return "comment";
          if (stream.match(/^"(?:[^"\\]|\\.)*"/)) return "string";
          if (stream.match(/^\b(true|false|null)\b/)) return "atom";
          if (stream.match(/^\b\d+(\.\d+)?\b/)) return "number";
          if (stream.match(/^[a-zA-Z_][a-zA-Z0-9_'-]*(?=\s*=)/)) return "def";
          stream.next();
          return null;
        },
      }));
    }
    cm = window.CodeMirror.fromTextArea(area, {
      mode: "nix",
      lineNumbers: true,
      tabSize: 2,
      indentUnit: 2,
      extraKeys: {
        Tab: (editor) => {
          editor.replaceSelection("  ", "end");
          check();
        },
      },
    });
    cm.setSize("100%", "55vh");
    cm.on("change", check);
  } else {
    area.oninput = check;
    area.onkeydown = (event) => {
      if (event.key === "Tab") {
        event.preventDefault();
        const start = area.selectionStart;
        const end = area.selectionEnd;
        area.value = area.value.slice(0, start) + "  " + area.value.slice(end);
        area.selectionStart = area.selectionEnd = start + 2;
        check();
      }
    };
  }
  check();
  document.getElementById("raw-save").onclick = async () => {
    const content = value();
    closeModal();
    await stageFile(path, content);
  };
}

function renderUsers() {
  const users = state.cluster.users || {};
  return `
    <div class="row">
      <div class="panel col" style="max-width:360px">
        <strong>New user component</strong>
        <div class="field"><label>Name</label><input id="user-name" /></div>
        <div class="field"><label>Description</label><input id="user-description" /></div>
        <div class="field"><label>Groups (space separated)</label><input id="user-groups" value="wheel" /></div>
        <div class="field"><label>SSH keys (one per line)</label><textarea id="user-keys" style="min-height:70px"></textarea></div>
        <div class="field"><label>Shell</label><input id="user-shell" value="bash" /></div>
        <div class="field"><label>SOPS age recipient</label><input id="user-age" placeholder="age1..." /></div>
        <button class="primary" id="user-create">Create user</button>
      </div>
      <div class="panel col">
        <strong>Users</strong>
        ${Object.entries(users).map(([name, user]) => `
          <div class="list-item">
            <span><strong>${esc(name)}</strong> <span class="muted">${esc(user.description || "")}</span></span>
            <span><button data-edit-file="users/${esc(name)}.nix">Edit raw</button> <button class="danger" data-delete-kind="users" data-delete-name="${esc(name)}">Delete</button></span>
          </div>`).join("") || "<p class='muted'>No user components.</p>"}
      </div>
    </div>`;
}

function renderShares() {
  const shares = state.cluster.shares || {};
  return `
    <div class="row">
      <div class="panel col" style="max-width:360px">
        <strong>New share component</strong>
        <div class="field"><label>Name</label><input id="share-name" /></div>
        <div class="field"><label>Path</label><input id="share-path" value="/srv/share" /></div>
        <div class="field"><label>Clients (space separated)</label><input id="share-clients" /></div>
        <div class="field"><label><input type="checkbox" id="share-clustered" /> Clustered storage</label></div>
        <button class="primary" id="share-create">Create share</button>
      </div>
      <div class="panel col">
        <strong>Shares</strong>
        ${Object.entries(shares).map(([name, share]) => `
          <div class="list-item">
            <span><strong>${esc(name)}</strong> <span class="muted">${esc(share.path || "")}</span></span>
            <span><button data-edit-file="shares/${esc(name)}.nix">Edit raw</button> <button class="danger" data-delete-kind="shares" data-delete-name="${esc(name)}">Delete</button></span>
          </div>`).join("") || "<p class='muted'>No share components.</p>"}
      </div>
    </div>`;
}

function renderServices() {
  const services = state.cluster.services || {};
  return `
    <div class="row">
      <div class="panel col" style="max-width:400px">
        <strong>New service component</strong>
        <div class="field"><label>Name</label><input id="service-name" /></div>
        <div class="field"><label>Kind</label><select id="service-kind"><option>nixos</option><option>docker</option></select></div>
        <div class="field"><label>Image (docker only)</label><input id="service-image" /></div>
        <div class="field"><label>NixOS module body (native kinds)</label><textarea id="service-body" placeholder="      systemd.services.example = { ... };"></textarea></div>
        <button class="primary" id="service-create">Create service</button>
      </div>
      <div class="panel col">
        <strong>Services</strong>
        ${Object.entries(services).map(([name, service]) => `
          <div class="list-item">
            <span><strong>${esc(name)}</strong> <span class="muted">${esc(service.kind)} ${esc(service.image || "")}</span></span>
            <span><button data-edit-file="services/${esc(name)}.nix">Edit raw</button> <button class="danger" data-delete-kind="services" data-delete-name="${esc(name)}">Delete</button></span>
          </div>`).join("") || "<p class='muted'>No service components.</p>"}
      </div>
    </div>`;
}

function renderSecrets() {
  return `
    <div class="row">
      <div class="panel col" style="max-width:400px">
        <strong>New secret</strong>
        <p class="muted">Encrypted with sops through the worker; plaintext is never written to the flake.</p>
        <div class="field"><label>Secret name</label><input id="secret-name" /></div>
        <div class="field"><label>Plaintext value</label><textarea id="secret-value"></textarea></div>
        <button class="primary" id="secret-create">Encrypt and stage</button>
      </div>
      <div class="panel col">
        <strong>Secret files</strong>
        ${(state.cluster.secrets || []).map((file) => `<div class="list-item"><span>${esc(file)}</span><button data-edit-file="secrets/${esc(file)}">View</button></div>`).join("") || "<p class='muted'>No secret files.</p>"}
        <button id="sops-recipients">Rebuild .sops.yaml from node/user age recipients</button>
        <h4>.sops.yaml creation rules</h4>
        <div class="field"><textarea id="sops-config" style="min-height:120px">${esc(state.cluster.sopsConfig || "")}</textarea></div>
        <button id="sops-save">Stage .sops.yaml</button>
      </div>
    </div>`;
}

function renderNetworking() {
  const net = state.cluster.networking || {};
  return `
    <div class="panel" style="max-width:520px">
      <strong>Overlay networking</strong>
      <div class="field"><label><input type="checkbox" id="net-enabled" ${net.enabled ? "checked" : ""} /> Enable overlay networking</label></div>
      <div class="field"><label>Cluster domain</label><input id="net-domain" value="${esc(net.domain || "cluster.local")}" /></div>
      <div class="field"><label>Overlay listen port</label><input id="net-port" value="${esc(net.overlayPort || 51820)}" /></div>
      <button class="primary" id="net-save">Stage networking changes</button>
      <p class="muted">Gerbil tunnel settings, per-node overlay addresses and peer keys are edited in node host files through the raw editor or node form.</p>
    </div>`;
}

function bindFileActions() {
  document.querySelectorAll("[data-edit-file]").forEach((button) => {
    button.onclick = async () => {
      const path = button.dataset.editFile;
      const nodes = state.cluster.nodes || {};
      let content = "";
      if (path.startsWith("nodes/")) {
        const parts = path.split("/");
        content = nodes[parts[1]]?.raw?.[parts[2]] || "";
      } else if (path.startsWith("secrets/")) {
        const file = path.split("/").slice(1).join("/");
        content = state.cluster.secretFiles?.[file] || "";
      } else {
        const cluster = state.cluster;
        const component = cluster[path.split("/")[0]]?.[path.split("/")[1].replace(/\.nix$/, "")];
        content = component?.content || "";
      }
      rawEditor(path, content);
    };
  });
  document.querySelectorAll("[data-delete-kind]").forEach((button) => {
    button.onclick = async () => {
      const kind = button.dataset.deleteKind;
      const name = button.dataset.deleteName;
      if (confirm(`Stage deletion of ${kind}/${name}.nix?`)) {
        await deleteFile(`${kind}/${name}.nix`);
      }
    };
  });
}

function bindUsers() {
  const button = document.getElementById("user-create");
  if (!button) return;
  button.onclick = async () => {
    await api("/api/users", {
      method: "POST",
      body: {
        name: document.getElementById("user-name").value.trim(),
        description: document.getElementById("user-description").value.trim(),
        groups: document.getElementById("user-groups").value.trim().split(/\s+/).filter(Boolean),
        keys: document.getElementById("user-keys").value.trim().split(/\n+/).map((v) => v.trim()).filter(Boolean),
        shell: document.getElementById("user-shell").value.trim(),
        ageRecipient: document.getElementById("user-age").value.trim(),
      },
    });
    await refresh();
  };
}

function bindShares() {
  const button = document.getElementById("share-create");
  if (!button) return;
  button.onclick = async () => {
    await api("/api/shares", {
      method: "POST",
      body: {
        name: document.getElementById("share-name").value.trim(),
        path: document.getElementById("share-path").value.trim(),
        clients: document.getElementById("share-clients").value.trim().split(/\s+/).filter(Boolean),
        clustered: document.getElementById("share-clustered").checked,
      },
    });
    await refresh();
  };
}

function bindServices() {
  const button = document.getElementById("service-create");
  if (!button) return;
  button.onclick = async () => {
    await api("/api/services", {
      method: "POST",
      body: {
        name: document.getElementById("service-name").value.trim(),
        kind: document.getElementById("service-kind").value,
        image: document.getElementById("service-image").value.trim(),
        body: document.getElementById("service-body").value,
      },
    });
    await refresh();
  };
}

function bindSecrets() {
  const recipients = document.getElementById("sops-recipients");
  if (recipients) recipients.onclick = async () => {
    try {
      await api("/api/secrets/recipients", { method: "POST", body: {} });
      await refresh();
      toast("Staged .sops.yaml from recipients");
    } catch (error) {
      toast(error.message);
    }
  };
  const sopsSave = document.getElementById("sops-save");
  if (sopsSave) sopsSave.onclick = async () => {
    await api("/api/secrets/config", {
      method: "POST",
      body: { content: document.getElementById("sops-config").value },
    });
    await refresh();
  };
  const button = document.getElementById("secret-create");
  if (!button) return;
  button.onclick = async () => {
    try {
      await api("/api/secrets", {
        method: "POST",
        body: {
          name: document.getElementById("secret-name").value.trim(),
          plaintext: document.getElementById("secret-value").value,
        },
      });
      document.getElementById("secret-value").value = "";
      await refresh();
    } catch (error) {
      toast(error.message);
    }
  };
}

function bindNetworking() {
  const button = document.getElementById("net-save");
  if (!button) return;
  button.onclick = async () => {
    await api("/api/networking", {
      method: "POST",
      body: {
        enabled: document.getElementById("net-enabled").checked,
        domain: document.getElementById("net-domain").value.trim(),
        port: Number(document.getElementById("net-port").value),
      },
    });
    await refresh();
  };
}

function render() {
  if (!state.session) return renderLogin();
  const body = {
    cluster: renderCluster,
    nodes: renderNodes,
    users: renderUsers,
    shares: renderShares,
    services: renderServices,
    secrets: renderSecrets,
    networking: renderNetworking,
  }[state.view]();
  app.innerHTML = renderTopbar() + `<div class="content">${body}</div>`;
  bindTopbar();
  bindFileActions();
  if (state.view === "cluster") bindCluster();
  if (state.view === "nodes") {
    bindNodes();
    loadNodeStatuses();
  }
  if (state.view === "users") bindUsers();
  if (state.view === "shares") bindShares();
  if (state.view === "services") bindServices();
  if (state.view === "secrets") bindSecrets();
  if (state.view === "networking") bindNetworking();
}

async function boot() {
  await applyTheme();
  const params = new URLSearchParams(location.search);
  let session = await fetch("/api/session").then((r) => r.json());
  state.mode = session.mode;
  const bootToken = params.get("token");
  if (!session.authenticated && bootToken) {
    try {
      session = await api("/api/session", { method: "POST", body: { token: bootToken } });
      history.replaceState({}, "", "/");
    } catch {}
  }
  const bootView = params.get("view");
  if (state.mode && bootView && views.includes(bootView)) state.view = bootView;
  if (session.authenticated) {
    state.session = session;
    if (session.selectedNode) state.selectedNode = session.selectedNode;
    state.jobs = await api("/api/jobs");
    await refresh();
    if (params.get("noevents") !== "1") startEvents();
  } else {
    renderLogin();
  }
}

boot();
