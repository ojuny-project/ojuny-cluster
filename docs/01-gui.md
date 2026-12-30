# 01 - Cluster GUI

The GUI is built from one Rust engine, one HTTP server binary and one static
frontend. It is packaged twice:

- `packages.ojuny-cluster-gui-run` is `apps.default` and the `nix run` target.
  It edits a writable working tree in place, defaults to the invoking working
  directory, prints a one-time token URL, and does not require PAM or root.
  It refuses a `/nix/store` path.
- `packages.ojuny-cluster-gui` is the installed daemon package. The cluster
  master module starts it in `service` mode with the configured PAM service,
  flake path, bind address, port and state directory. Mutating operations run
  through the worker subprocess as the signed-in account.

```console
nix run .# -- --flake .
nix run .#ojuny-cluster-gui-run -- --flake ./fixture --node ojuny
```

## Layout

- `gui/engine/src/lib.rs`: JSON parser/serializer, repository scanner, node
  and component model, template writers, Nix parse and bracket validation,
  atomic save, diff.
- `gui/server/src/main.rs`: std-only HTTP server, session and token login,
  CSRF, PAM through `pamtester`, worker subprocess, API routes, jobs and SSE.
- `gui/frontend/`: top bar shell with cluster, nodes, users, shares, services,
  secrets and networking views; raw Nix editor modal; diff and save bar.
- `modules/gui/00-service.nix`: `ojuny-cluster-ui` systemd service module.
- `modules/flake/gui.nix`: package, app and check wiring.

## API groups

- `/api/session`: login, session state and logout.
- `/api/cluster`: full node, component, link, secret and networking scan.
- `/api/stage`, `/api/diff`, `/api/save`, `/api/discard`: staged edits, diff,
  validation and atomic save.
- `/api/nodes`, `/api/nodes/<name>/...`: node create, edit, promote and
  component membership.
- `/api/users`, `/api/shares`, `/api/services`: create component modules.
- `/api/links`: cluster and firewall link storage in `cluster/links.json`.
- `/api/networking`: shared overlay settings in the networking page module.
- `/api/secrets`: list and encrypt new secret files through `sops`;
  `/api/secrets/config` reads and stages `.sops.yaml`.
- `/api/terminal` and `/api/jobs`: push updates, ISO builds, reboot and SSH
  terminal commands; `/api/jobs/<id>/confirm` records confirmation.
- `/api/events`: server-sent events for saves and job state.

Session mutations require the session CSRF token and reject cross-origin
`Origin` headers. Service-mode PAM logins are throttled after repeated
failures. Jobs list persists in `<state-dir>/jobs.json`; audit entries append
to `<state-dir>/audit.log`. Save opens the staged diff and requires explicit
confirmation before writing.

## Checks

- `checks.gui-package`: both package outputs exist.
- `checks.gui-smoke`: starts run mode on a temp copy, logs in, lists the
  cluster, stages a user, saves it in place, and verifies an invalid save is
  rejected without writing the file.
- `checks.cluster-vm`: existing cluster VM test.
