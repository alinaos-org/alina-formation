# A small NixOS computer for scripts/try_second_computer.py. It has its own
# kernel, disk and Nix store, and runs this checkout's Formation.
# With `models`, it also serves models with Ollama. `memory` and `disk` are in MiB.
{ flake, key, models ? false, memory ? 2048, disk ? 6144 }:
let
  f = builtins.getFlake flake;
  system = "x86_64-linux";
  pkgs = f.inputs.nixpkgs.legacyPackages.${system};
in (f.inputs.nixpkgs.lib.nixosSystem {
  inherit system;
  modules = [
    "${f.inputs.nixpkgs}/nixos/modules/virtualisation/qemu-vm.nix"
    "${f.inputs.nixpkgs}/nixos/modules/profiles/minimal.nix"
    f.nixosModules.default
    ({ lib, ... }: {
      networking.hostName = "tower";
      system.stateVersion = "26.05";
      programs.formation.enable = true;
      services.openssh = { enable = true; settings.PasswordAuthentication = false; };
      # An ordinary account: no wheel, not trusted by the Nix daemon.
      users.users.owner = {
        isNormalUser = true;
        linger = true;
        openssh.authorizedKeys.keyFiles = [ key ];
      };
      users.users.root.openssh.authorizedKeys.keyFiles = [ key ];
      # Stands in for a client only. Checks get their own tools from the sender.
      environment.systemPackages = [ pkgs.python3Minimal ];
      services.ollama = {
        enable = models;
        environmentVariables = { OLLAMA_NO_CLOUD = "1"; OLLAMA_MAX_LOADED_MODELS = "1"; };
      };
      virtualisation = {
        graphics = false;
        memorySize = memory;
        cores = if models then 6 else 2;
        diskSize = disk;
        # Its own store, so a tool that is only on the sending computer is really missing there.
        useNixStoreImage = true;
        writableStore = true;
        writableStoreUseTmpfs = false;
        mountHostNixStore = false;
      };
    })
  ];
}).config.system.build.vm
