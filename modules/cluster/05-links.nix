{ self, ... }:
{
  flake.modules.nixos.cluster-docker =
    { config, lib, pkgs, ... }:
    let
      cfg = config.ojuny.cluster;
      services = self.cluster.services or { };
      topology = self.lib.cluster.topology.services;
      dockerServices = lib.filterAttrs (_: meta: (meta.kind or "nixos") == "docker") services;
      nodesFor = name: topology.${name}.nodes or [ ];
      assigned = lib.filterAttrs (name: _: lib.elem cfg.hostname (nodesFor name)) dockerServices;
      standaloneNames = lib.attrNames (lib.filterAttrs (name: _: lib.length (nodesFor name) <= 1) assigned);
      clusteredAll = lib.filterAttrs (name: _: lib.length (nodesFor name) > 1) dockerServices;

      containerFor =
        name:
        let
          meta = dockerServices.${name};
        in
        {
          ${name} = {
            image = meta.image or (throw "ojuny-cluster: docker service ${name} needs image");
            ports = map (
              port: "${toString port.port}:${toString port.port}/${port.protocol or "tcp"}"
            ) (meta.ports or [ ]);
            environment = meta.environment or { };
            volumes = meta.volumes or [ ];
          };
        };

      firstMaster = if cfg.masters != [ ] then lib.head cfg.masters else cfg.hostname;
      isLeader = cfg.role == "master" && cfg.hostname == firstMaster;

      yamlFor =
        name:
        let
          meta = dockerServices.${name};
          nodes = nodesFor name;
          ports = map (
            port: "      - \"${toString port.port}:${toString port.port}/${port.protocol or "tcp"}\""
          ) (meta.ports or [ ]);
          environment = lib.mapAttrsToList (
            key: value: "      - \"${key}=${value}\""
          ) (meta.environment or { });
        in
        [
          "  ${name}:"
          "    image: \"${meta.image or (throw "ojuny-cluster: docker service ${name} needs image")}\""
          "    deploy:"
          "      replicas: ${toString (lib.length nodes)}"
          "      placement:"
          "        constraints:"
          "          - \"node.labels.ojuny.cluster.service.${name} == true\""
        ]
        ++ lib.optionals (ports != [ ]) ([ "    ports:" ] ++ ports)
        ++ lib.optionals (environment != [ ]) ([ "    environment:" ] ++ environment);

      stackYaml = lib.concatStringsSep "\n" (
        [
          "version: \"3.8\""
          "services:"
        ]
        ++ lib.flatten (map yamlFor (lib.attrNames clusteredAll))
      );

      stackFile = pkgs.writeText "ojuny-cluster-stack.yml" stackYaml;

      labelCommands = lib.concatMap (
        name:
        map (
          node: "docker node update --label-add ojuny.cluster.service.${name}=true ${node}"
        ) (nodesFor name)
      ) (lib.attrNames clusteredAll);

      stackStart = pkgs.writeShellApplication {
        name = "ojuny-cluster-stack-start";
        runtimeInputs = [
          pkgs.docker
          pkgs.coreutils
        ];
        text = ''
          set -eu
          ${lib.concatStringsSep "\n" (map (command: command + " || true") labelCommands)}
          docker stack deploy --with-registry-auth -c '${stackFile}' ojuny-cluster
        '';
      };

      portsFor =
        protocol:
        name:
        map (port: port.port) (
          lib.filter (port: (port.protocol or "tcp") == protocol) (dockerServices.${name}.ports or [ ])
        );

      assignedNames = lib.attrNames assigned;
    in
    {
      config = lib.mkIf cfg.enable {
        virtualisation.oci-containers.backend = lib.mkIf (standaloneNames != [ ]) "docker";
        virtualisation.oci-containers.containers = lib.mkIf (standaloneNames != [ ]) (
          lib.foldl' (acc: name: acc // containerFor name) { } standaloneNames
        );

        networking.firewall.allowedTCPPorts = lib.mkIf (assignedNames != [ ]) (
          lib.unique (lib.concatMap (portsFor "tcp") assignedNames)
        );
        networking.firewall.allowedUDPPorts = lib.mkIf (assignedNames != [ ]) (
          lib.unique (lib.concatMap (portsFor "udp") assignedNames)
        );

        environment.etc."ojuny-cluster/stack.yml" = lib.mkIf isLeader {
          source = stackFile;
          mode = "0644";
        };

        systemd.services.ojuny-cluster-stack = lib.mkIf (isLeader && clusteredAll != { }) {
          description = "Deploy the Ojuny cluster Swarm stack";
          wantedBy = [ "multi-user.target" ];
          after = [
            "ojuny-cluster-swarm.service"
            "docker.service"
          ];
          requires = [ "docker.service" ];
          serviceConfig = {
            Type = "oneshot";
            RemainAfterExit = true;
            ExecStart = "${stackStart}/bin/ojuny-cluster-stack-start";
          };
        };
      };
    };
}
