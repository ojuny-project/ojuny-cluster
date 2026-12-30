{ self, ... }:
{
  cluster.nodeComponents.node-01 = [
    # "user-alice"
    # "service-web"
  ];

  flake.modules.nixos.node-01-imports =
    { ... }:
    {
      imports = self.lib.cluster.componentModules "node-01";
    };
}
