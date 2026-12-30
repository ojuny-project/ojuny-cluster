{ pkgs, lib, ... }:
{
  description = "Fixture web service";
  image = "docker.io/library/nginx:alpine";
  ports = [
    {
      name = "http";
      port = 80;
      protocol = "tcp";
    }
  ];
  environment = {
    NGINX_ENTRYPOINT_QUIET_LOGS = "1";
  };
  volumes = [ ];
}
