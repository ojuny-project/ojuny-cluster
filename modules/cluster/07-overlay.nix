{
  flake.modules.nixos.cluster-overlay =
    { config, lib, ... }:
    let
      cfg = config.ojuny.cluster;
      overlay = cfg.overlay;
    in
    {
      config = lib.mkIf (cfg.enable && overlay.enable) {
        networking.firewall.trustedInterfaces = [ "ojuny-cluster" ];
        networking.firewall.allowedUDPPorts = [ overlay.port ];
        boot.kernel.sysctl."net.ipv4.ip_forward" = lib.mkIf overlay.entry 1;

        networking.wireguard.interfaces.ojuny-cluster = lib.mkIf (overlay.address != "") {
          ips = [ "${overlay.address}/${toString overlay.prefixLength}" ];
          listenPort = overlay.port;
          privateKeyFile = overlay.privateKeyFile;
          peers = map (
            peer:
            {
              publicKey = peer.publicKey;
              allowedIPs = peer.allowedIPs;
              persistentKeepalive = peer.persistentKeepalive;
            }
            // lib.optionalAttrs (peer.endpoint != "") { endpoint = peer.endpoint; }
          ) overlay.peers;
        };
      };
    };
}
