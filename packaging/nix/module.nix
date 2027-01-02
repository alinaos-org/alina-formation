# One module for both NixOS and Home Manager. `place` puts the package where
# each of them keeps programs. The flake passes its own packages.
{ packages, place }:
{ config, lib, pkgs, ... }:
let
  cfg = config.programs.formation;
  own = packages.${pkgs.stdenv.hostPlatform.system} or (throw "Formation supports x86_64-linux only.");
in {
  options.programs.formation = {
    enable = lib.mkEnableOption "Formation by Alina, a local-first workstation for improving projects with AI";
    dictation = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Include offline English dictation and a local voice that can read results aloud. Both are off until you use them. Adds a speech model of about 75 MB.";
    };
    package = lib.mkOption {
      type = lib.types.package;
      default = if cfg.dictation then own.voice else own.default;
      defaultText = lib.literalMD "this flake's `default` package, or `voice` with dictation";
      description = "The Formation package to install.";
    };
  };
  config = lib.mkIf cfg.enable (place cfg.package);
}
