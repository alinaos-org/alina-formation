# Boot a new NixOS machine that has only the module turned on, open the offline
# example in a Wayland session and keep a picture. Home Manager is not an input
# of this flake, so its module is evaluated against a stand-in for its option.
{ pkgs, formation }:
let
  inherit (pkgs) lib;
  home = settings: (lib.evalModules {
    specialArgs = { inherit pkgs; };
    modules = [
      formation.homeModules.default
      { options.home.packages = lib.mkOption { type = lib.types.listOf lib.types.package; default = []; }; }
      { programs.formation = settings; }
    ];
  }).config.home.packages;
in
assert home { } == [ ];
assert home { enable = true; } == [ formation.packages.x86_64-linux.default ];
assert home { enable = true; dictation = true; } == [ formation.packages.x86_64-linux.voice ];
pkgs.testers.runNixOSTest {
  name = "formation-installed";
  nodes.machine = {
    imports = [ formation.nixosModules.default ];
    programs.formation.enable = true;
    programs.sway.enable = true;
    hardware.graphics.enable = true;
    fonts.packages = [ pkgs.dejavu_fonts ];
    environment.systemPackages = [ pkgs.grim ];
    environment.variables = { WLR_RENDERER = "pixman"; WLR_NO_HARDWARE_CURSORS = "1"; };
    users.users.someone = { isNormalUser = true; uid = 1000; };
    services.getty.autologinUser = "someone";
    environment.loginShellInit = ''
      [ "$(tty)" = /dev/tty1 ] && exec sway --unsupported-gpu > /tmp/sway.log 2>&1
    '';
    virtualisation = { memorySize = 2048; cores = 2; qemu.options = [ "-vga none -device virtio-gpu-pci" ]; };
  };
  testScript = ''
    import json
    def user(command):
        return machine.succeed(f"su - someone -c '{command}'")
    machine.wait_for_unit("multi-user.target")
    assert "formation-local" in user("formation-local --version")
    machine.wait_for_file("/run/user/1000/wayland-1")
    ask = "{\\\"v\\\":1,\\\"action\\\":{\\\"action\\\":\\\"ready\\\"}}"
    ready = json.loads(machine.succeed(
        f"su - someone -c 'XDG_RUNTIME_DIR=/run/user/1000 formation-local --workbench' <<< \"{ask}\""))
    print(ready)
    machine.succeed("su - someone -c 'XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 formation-desktop --demo > /tmp/formation.log 2>&1 &'")
    machine.wait_until_succeeds("su - someone -c 'SWAYSOCK=$(ls /run/user/1000/sway-ipc.*) swaymsg -t get_tree' | grep dev.alina.formation.gpui", timeout=60)
    machine.sleep(5)
    user("XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 grim /tmp/demo.png")
    machine.copy_from_machine("/tmp/demo.png")
    print(machine.succeed("cat /tmp/formation.log"))
    machine.succeed("pgrep -f formation-gpui")
  '';
}
