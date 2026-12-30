{ self, ... }:
{
  cluster.shares.example = {
    path = "/srv/example";
    clients = [ ];
  };

  flake.modules.nixos.share-example =
    { config, lib, ... }:
    {
      # Find the nodes sharing this component through flake metadata when needed.
      services.nfs.server.enable = true;
      services.nfs.server.exports = ''
        ${self.cluster.shares.example.path} *(ro)
      '';
    };
}
