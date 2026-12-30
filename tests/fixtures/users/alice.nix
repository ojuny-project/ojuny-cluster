{ pkgs, lib, ... }:
{
  description = "Fixture Alice";
  extraGroups = [ "wheel" ];
  opensshKeys = [ "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFixtureKeyOnly alice@fixture" ];
}
