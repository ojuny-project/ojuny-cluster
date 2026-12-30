{ self, pkgs }:
pkgs.testers.nixosTest {
  name = "ojuny-cluster-gui";

  nodes.master =
    { lib, ... }:
    {
      imports = [ self.nixosModules.master ];
      networking.hostName = "master";
      ojuny.cluster.enable = true;
      ojuny.cluster.role = lib.mkForce "master";
      ojuny.cluster.hostname = "master";
      ojuny.cluster.masters = [ "master" ];
      ojuny.cluster.nodeAddresses = {
        master = "10.44.0.1";
      };
      ojuny.cluster.swarm.enable = false;
      ojuny.cluster.replication.enable = false;
      ojuny.cluster.ui.enable = true;
      ojuny.cluster.ui.package = self.packages.${pkgs.stdenv.hostPlatform.system}.ojuny-cluster-gui;
      ojuny.cluster.ui.listenAddress = "127.0.0.1";
      ojuny.cluster.ui.port = 8787;
      ojuny.cluster.ui.pamService = "ojuny-cluster";
      ojuny.cluster.flakePath = lib.mkForce "/tmp/gui-flake";
      ojuny.cluster.stateDir = "/var/lib/ojuny-cluster";
      ojuny.cluster.ui.stateDir = "/var/lib/ojuny-cluster/ui";
      users.users.alice = {
        isNormalUser = true;
        initialPassword = "secret";
        extraGroups = [ "wheel" ];
      };
      environment.systemPackages = [ pkgs.curl ];
      system.activationScripts.copyGuiFlake = ''
        mkdir -p /tmp/gui-flake
        cp -a ${self.outPath}/. /tmp/gui-flake/
      '';
    };

  testScript = ''
    start_all()
    master.wait_for_unit("ojuny-cluster-ui.service")
    master.succeed("chmod -R u+w /tmp/gui-flake && chown -R alice /tmp/gui-flake")

    unauth_status = master.succeed("curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:8787/api/cluster")
    assert unauth_status == "401", unauth_status

    login = master.succeed(
        "curl -s -c /tmp/cookie -H 'Content-Type: application/json' "
        "-d '{\"username\":\"alice\",\"password\":\"secret\"}' http://127.0.0.1:8787/api/session"
    )
    assert '"authenticated":true' in login, login
    import re
    match = re.search(r'"csrf":"([^"]+)"', login)
    assert match, login
    csrf = match.group(1)

    status = master.succeed(
        "curl -s -o /tmp/create.json -w '%{http_code}' -b /tmp/cookie "
        "-H 'X-CSRF-Token: " + csrf + "' -H 'Content-Type: application/json' "
        "-d '{\"name\":\"bob\",\"description\":\"Bob\",\"groups\":[\"wheel\"],\"keys\":[],\"shell\":\"bash\"}' "
        "http://127.0.0.1:8787/api/users"
    )
    assert status == "200", status

    save_status = master.succeed(
        "curl -s -o /tmp/save.json -w '%{http_code}' -b /tmp/cookie "
        "-H 'X-CSRF-Token: " + csrf + "' -H 'Content-Type: application/json' "
        "-d '{}' http://127.0.0.1:8787/api/save"
    )
    assert save_status == "200", master.succeed("cat /tmp/save.json")
    master.succeed("test -f /tmp/gui-flake/users/bob.nix")
    master.succeed("grep -q 'users.users.bob' /tmp/gui-flake/users/bob.nix")

    bad_status = master.succeed(
        "curl -s -o /tmp/badlogin.json -w '%{http_code}' -H 'Content-Type: application/json' "
        "-d '{\"username\":\"alice\",\"password\":\"wrong\"}' http://127.0.0.1:8787/api/session"
    )
    assert bad_status == "401", bad_status
  '';
}
