{ self, ... }:
{
  cluster.nodeComponents.@HOSTNAME@ = [
    # "user-example"
    # "service-example"
  ];

  flake.modules.nixos.@HOSTNAME@-imports =
    { ... }:
    {
      imports = self.lib.cluster.componentModules "@HOSTNAME@";
    };
}
