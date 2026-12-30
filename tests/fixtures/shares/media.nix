{ pkgs, lib, ... }:
{
  path = "/srv/media";
  clients = [ "10.44.0.2" ];
  clustered = false;
}
