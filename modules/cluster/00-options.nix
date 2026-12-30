{
  flake.modules.nixos.cluster-options =
    { config, lib, ... }:
    {
      options.ojuny.cluster = {
        enable = lib.mkOption {
          type = lib.types.bool;
          default = true;
          description = "Enable Ojuny cluster membership on this host.";
        };
        role = lib.mkOption {
          type = lib.types.enum [ "master" "node" ];
          default = "node";
          description = "Cluster role for this host.";
        };
        hostname = lib.mkOption {
          type = lib.types.str;
          default = "ojuny";
          description = "Cluster hostname for this node.";
        };
        domain = lib.mkOption {
          type = lib.types.str;
          default = "cluster.local";
          description = "Cluster DNS domain.";
        };
        flakePath = lib.mkOption {
          type = lib.types.str;
          default = "/var/lib/ojuny-cluster/flake";
          description = "Path of the cluster flake repository on masters.";
        };
        stateDir = lib.mkOption {
          type = lib.types.str;
          default = "/var/lib/ojuny-cluster";
          description = "Cluster state directory.";
        };
        masters = lib.mkOption {
          type = lib.types.listOf lib.types.str;
          default = [ ];
          description = "Master node hostnames.";
        };
        nodeAddresses = lib.mkOption {
          type = lib.types.attrsOf lib.types.str;
          default = { };
          description = "Overlay addresses keyed by cluster hostname.";
        };
        topology = lib.mkOption {
          type = lib.types.attrsOf lib.types.anything;
          default = { };
          description = "Computed cluster topology from the flake components.";
        };

        swarm = {
          enable = lib.mkOption {
            type = lib.types.bool;
            default = true;
            description = "Run Docker Swarm on this node.";
          };
          managerTokenFile = lib.mkOption {
            type = lib.types.str;
            default = "${config.ojuny.cluster.stateDir}/swarm/manager-token";
            description = "Path to the Swarm manager join token on follower masters.";
          };
          workerTokenFile = lib.mkOption {
            type = lib.types.str;
            default = "${config.ojuny.cluster.stateDir}/swarm/worker-token";
            description = "Path to the Swarm worker join token on nodes.";
          };
        };

        ui = {
          enable = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = "Enable the bespoke cluster webUI service on masters.";
          };
          package = lib.mkOption {
            type = lib.types.nullOr lib.types.package;
            default = null;
            description = "Cluster webUI package. Must expose bin/ojuny-cluster-ui when set.";
          };
          port = lib.mkOption {
            type = lib.types.port;
            default = 8787;
            description = "Cluster webUI listen port.";
          };
          listenAddress = lib.mkOption {
            type = lib.types.str;
            default = "0.0.0.0";
            description = "Cluster webUI listen address.";
          };
          pamService = lib.mkOption {
            type = lib.types.str;
            default = "ojuny-cluster";
            description = "PAM service name used by the webUI.";
          };
          user = lib.mkOption {
            type = lib.types.str;
            default = "ojuny-cluster";
            description = "System account running the webUI service.";
          };
          stateDir = lib.mkOption {
            type = lib.types.str;
            default = "${config.ojuny.cluster.stateDir}/ui";
            description = "WebUI state directory.";
          };
          themeFile = lib.mkOption {
            type = lib.types.str;
            default = "/etc/ojuny-cluster/theme.json";
            description = "Optional base16 theme JSON file (Stylix palette).";
          };
        };

        replication = {
          enable = lib.mkOption {
            type = lib.types.bool;
            default = true;
            description = "Replicate the flake repository to follower masters.";
          };
          leader = lib.mkOption {
            type = lib.types.str;
            default = "ojuny";
            description = "Master that owns writes and commits to the flake repository.";
          };
          branch = lib.mkOption {
            type = lib.types.str;
            default = "main";
            description = "Replicated branch.";
          };
          remoteUrl = lib.mkOption {
            type = lib.types.str;
            default = "";
            description = "Git remote URL for the leader repository.";
          };
          interval = lib.mkOption {
            type = lib.types.str;
            default = "1min";
            description = "Replication timer interval.";
          };
        };

        secrets = {
          enable = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = "Enable sops-nix secret wiring.";
          };
          ageKeyFile = lib.mkOption {
            type = lib.types.str;
            default = "/var/lib/sops-nix/key.txt";
            description = "Age key file used by sops-nix on this node.";
          };
          directory = lib.mkOption {
            type = lib.types.path;
            default = ./../../secrets;
            description = "Directory holding sops secret files.";
          };
        };

        overlay = {
          enable = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = "Enable the overlay network on this node.";
          };
          address = lib.mkOption {
            type = lib.types.str;
            default = "";
            description = "Overlay IPv4 address for this node.";
          };
          prefixLength = lib.mkOption {
            type = lib.types.int;
            default = 16;
            description = "Overlay address prefix length.";
          };
          port = lib.mkOption {
            type = lib.types.port;
            default = 51820;
            description = "Overlay WireGuard listen port.";
          };
          privateKeyFile = lib.mkOption {
            type = lib.types.str;
            default = "/run/ojuny-cluster/secrets/wireguard-private-key";
            description = "WireGuard private key file provided by sops.";
          };
          peers = lib.mkOption {
            type = lib.types.listOf (
              lib.types.submodule {
                options = {
                  publicKey = lib.mkOption {
                    type = lib.types.str;
                    description = "Peer WireGuard public key.";
                  };
                  endpoint = lib.mkOption {
                    type = lib.types.str;
                    default = "";
                    description = "Peer endpoint host:port.";
                  };
                  allowedIPs = lib.mkOption {
                    type = lib.types.listOf lib.types.str;
                    default = [ ];
                    description = "Allowed IPs for the peer.";
                  };
                  persistentKeepalive = lib.mkOption {
                    type = lib.types.int;
                    default = 25;
                    description = "Persistent keepalive seconds.";
                  };
                };
              }
            );
            default = [ ];
            description = "Overlay WireGuard peers.";
          };
          entry = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = "Act as overlay entry and exit node.";
          };
          dnsEnable = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = "Run cluster DNS on this node.";
          };
          proxyEnable = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = "Run cluster reverse proxy on this node.";
          };
          gerbilPackage = lib.mkOption {
            type = lib.types.nullOr lib.types.package;
            default = null;
            description = "Optional gerbil tunnel package for relay and client.";
          };
        };

        deploy = {
          sshUser = lib.mkOption {
            type = lib.types.str;
            default = "root";
            description = "SSH user for deploy-rs.";
          };
          sshPort = lib.mkOption {
            type = lib.types.port;
            default = 22;
            description = "SSH port for deploy-rs.";
          };
          magicRollback = lib.mkOption {
            type = lib.types.bool;
            default = true;
            description = "Use deploy-rs magic rollback.";
          };
          autoRollback = lib.mkOption {
            type = lib.types.bool;
            default = true;
            description = "Use deploy-rs automatic rollback.";
          };
          confirmTimeout = lib.mkOption {
            type = lib.types.int;
            default = 60;
            description = "Magic rollback confirmation timeout in seconds.";
          };
        };
      };
    };
}
