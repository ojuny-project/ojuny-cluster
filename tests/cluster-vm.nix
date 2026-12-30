{ self, pkgs }:
pkgs.testers.nixosTest {
  name = "ojuny-cluster";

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
        node = "10.44.0.2";
      };
      ojuny.cluster.overlay.enable = true;
      ojuny.cluster.overlay.address = "10.44.0.1";
      ojuny.cluster.overlay.dnsEnable = false;
      ojuny.cluster.overlay.proxyEnable = false;
      ojuny.cluster.replication.enable = false;
      system.activationScripts.ojunyWgKey = ''
        mkdir -p /run/ojuny-cluster/secrets
        ${pkgs.wireguard-tools}/bin/wg genkey > /run/ojuny-cluster/secrets/wireguard-private-key
        chmod 600 /run/ojuny-cluster/secrets/wireguard-private-key
      '';
    };

  nodes.node =
    { lib, ... }:
    {
      imports = [ self.nixosModules.node ];
      networking.hostName = "node";
      ojuny.cluster.enable = true;
      ojuny.cluster.role = lib.mkForce "node";
      ojuny.cluster.hostname = "node";
      ojuny.cluster.masters = [ "master" ];
      ojuny.cluster.nodeAddresses = {
        master = "10.44.0.1";
        node = "10.44.0.2";
      };
      ojuny.cluster.overlay.enable = true;
      ojuny.cluster.overlay.address = "10.44.0.2";
      system.activationScripts.ojunyWgKey = ''
        mkdir -p /run/ojuny-cluster/secrets
        ${pkgs.wireguard-tools}/bin/wg genkey > /run/ojuny-cluster/secrets/wireguard-private-key
        chmod 600 /run/ojuny-cluster/secrets/wireguard-private-key
      '';
    };

  testScript = ''
    master.wait_for_unit("multi-user.target")
    node.wait_for_unit("multi-user.target")

    master.wait_for_unit("docker.service")
    master.wait_for_unit("ojuny-cluster-swarm.service")
    master.succeed("docker info --format '{{.Swarm.LocalNodeState}}' | grep -q active")

    token = master.succeed("docker swarm join-token -q worker").strip()
    node.succeed("systemctl stop ojuny-cluster-swarm.service || true")
    node.succeed("mkdir -p /var/lib/ojuny-cluster/swarm")
    node.succeed(f"printf '%s' '{token}' > /var/lib/ojuny-cluster/swarm/worker-token")
    node.succeed("systemctl start ojuny-cluster-swarm.service")
    node.wait_for_unit("ojuny-cluster-swarm.service")
    master.wait_until_succeeds("docker node ls | grep -q node")

    master.succeed("ip link show ojuny-cluster")
    node.succeed("ip link show ojuny-cluster")

    master.succeed("test -e /etc/ojuny-cluster/catalog.json")
    node.succeed("test -e /etc/ojuny-cluster/catalog.json")
  '';
}
