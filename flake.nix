{
  description = "Formation Desktop and headless engine";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/c555305170f8bdcc9d420912c04cdf3d6d61d08c";
  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      version = "0.1.1";
      nativeLibraries = with pkgs; [ wayland libxkbcommon vulkan-loader libglvnd fontconfig freetype ];
      engine = pkgs.rustPlatform.buildRustPackage {
        pname = "formation-engine";
        inherit version;
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./engine ./examples ];
        };
        cargoLock.lockFile = ./Cargo.lock;
        meta.mainProgram = "formation";
      };
      renderer = pkgs.buildNpmPackage {
        pname = "formation-renderer";
        inherit version;
        src = ./ui;
        nodejs = pkgs.nodejs_22;
        npmDepsHash = "sha256-XutD7YL44DIfS3L5tbYlrRM7etW6XHWpWAWtbWP4w5o=";
        ESBUILD_BINARY_PATH = "${pkgs.esbuild}/bin/esbuild";
        preBuild = "cp -r ${./examples} ../examples";
        installPhase = "cp -r dist $out";
      };
      # GPUI 0.3 needs the same three compatibility edits in Cargo and Nix.
      gpuiCrates = pkgs.lib.mapAttrs (name: sha256: pkgs.fetchurl {
        url = "https://static.crates.io/crates/${name}/${name}-0.3.0.crate";
        inherit sha256;
      }) {
        gpui = "92c8921628e3982138048a3f759d156040a440ca299c99977a8472e4c311035c";
        gpui-macros = "162fc413a9240af4af03d54e03eb4d0f27854334243891dbcb53bf4a50662dfe";
        gpui_platform_linux = "661f1ddbc3dd778f083f4bdffc931dfc13ad02c6d4c1b6b434c4b85dbcf12f51";
      };
      nativeBase = pkgs.rustPlatform.buildRustPackage {
        pname = "formation-desktop";
        inherit version;
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [
            ./desktop/gpui/build.sh ./desktop/gpui/Cargo.toml
            ./desktop/gpui/Cargo.lock ./examples ./engine ./LICENSE
          ];
        };
        cargoRoot = "desktop/gpui";
        buildAndTestSubdir = "desktop/gpui";
        cargoLock.lockFile = ./desktop/gpui/Cargo.lock;
        nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
        buildInputs = nativeLibraries;
        postPatch = ''
          cache="$PWD/crates/registry/cache/index.crates.io-1949cf8c6b5b557f"
          mkdir -p "$cache" .cargo
          ${pkgs.lib.concatStringsSep "\n" (pkgs.lib.mapAttrsToList (name: path:
            ''ln -s ${path} "$cache/${name}-0.3.0.crate"'') gpuiCrates)}
          CARGO_HOME="$PWD/crates" bash desktop/gpui/build.sh prepare
          cat >.cargo/config.toml <<'PATCH'
          [patch.crates-io]
          gpui.path = "desktop/gpui/target/compat/gpui"
          gpui-macros.path = "desktop/gpui/target/compat/gpui-macros"
          gpui_platform_linux.path = "desktop/gpui/target/compat/gpui_platform_linux"
          PATCH
        '';
        postInstall = ''
          makeWrapper "$out/bin/formation-gpui" "$out/bin/formation-desktop" \
            --prefix LD_LIBRARY_PATH : "${pkgs.lib.makeLibraryPath nativeLibraries}:/run/opengl-driver/lib"
          install -Dm644 LICENSE "$out/share/doc/formation/LICENSE"
        '';
        meta.mainProgram = "formation-desktop";
      };
      # Keep the costly GPU stack independent of edits to desktop sources.
      nativeDeps = nativeBase.overrideAttrs (_: {
        pname = "formation-gpui-dependencies";
        preBuild = ''
          mkdir -p desktop/gpui/src
          echo 'fn main() {}' > desktop/gpui/src/main.rs
        '';
        doCheck = false;
        dontFixup = true;
        installPhase = "mv target $out";
      });
      gitRoots = pkgs.runCommand "formation-git-roots" {
        __structuredAttrs = true;
        exportReferencesGraph.git = [ pkgs.gitMinimal ];
      } ''
        ${pkgs.python3}/bin/python3 - "$NIX_ATTRS_JSON_FILE" > "$out" <<'PYTHON'
        import json, sys
        with open(sys.argv[1]) as file:
            for path in sorted(entry["path"] for entry in json.load(file)["git"]):
                print(path)
        PYTHON
      '';
      localWorker = pkgs.rustPlatform.buildRustPackage {
        pname = "formation-local";
        nativeBuildInputs = [ pkgs.pkg-config ];
        buildInputs = [ pkgs.sqlite ];
        # Keep supervision and namespace commands separate from the client's
        # search path. A minimal desktop session need not provide these tools.
        # Only the pinned Git closure and explicit read-only inputs enter
        # the development browser's temporary namespace.
        FORMATION_REPO_GIT = "${pkgs.gitMinimal}/bin/git";
        FORMATION_REPO_BWRAP = "${pkgs.bubblewrap}/bin/bwrap";
        FORMATION_REPO_ROOTS = gitRoots;
        # Reaches the owner's other computers. It reads no SSH settings.
        FORMATION_SSH = "${pkgs.openssh}/bin";
        FORMATION_TIMEOUT = "${pkgs.coreutils}/bin/timeout";
        FORMATION_UNSHARE = "${pkgs.lib.getBin pkgs.util-linuxMinimal}/bin/unshare";
        FORMATION_SETPRIV = "${pkgs.lib.getBin pkgs.util-linuxMinimal}/bin/setpriv";
        # Grok 2.0.15 unpacks its own dynamically linked Node helper. The
        # worker supplies these paths only to the native, read-only commands.
        FORMATION_GROK_BWRAP = "${pkgs.bubblewrap}/bin/bwrap";
        FORMATION_GROK_LD = "${pkgs.glibc}/lib/ld-linux-x86-64.so.2";
        FORMATION_GROK_LIBS = pkgs.lib.makeLibraryPath [ pkgs.glibc pkgs.stdenv.cc.cc.lib pkgs.zlib ];
        FORMATION_GROK_SHELL = "${pkgs.bash}/bin/bash";
        inherit version;
        src = pkgs.lib.fileset.toSource {
          root = ./local;
          fileset = pkgs.lib.fileset.unions [
            ./local/src ./local/tests ./local/iphone ./local/cloud.rs ./local/protocol.rs ./local/task.rs ./local/interaction.rs ./local/control_socket.rs ./local/develop.rs ./local/goals.rs ./local/workbench.rs ./local/Cargo.toml ./local/Cargo.lock
          ];
        };
        cargoLock.lockFile = ./local/Cargo.lock;
        meta.mainProgram = "formation-local";
      };
      # The command line. It holds no logic of its own and asks the worker that
      # is installed beside it, so desktopPackage copies it next to that worker.
      commandLine = pkgs.rustPlatform.buildRustPackage {
        pname = "formation-cli";
        inherit version;
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [ ./cli/Cargo.toml ./cli/Cargo.lock ./cli/src ./local/workbench.rs ];
        };
        cargoRoot = "cli";
        buildAndTestSubdir = "cli";
        cargoLock.lockFile = ./cli/Cargo.lock;
        postInstall = ''
          mkdir -p $out/share/{man/man1,bash-completion/completions,zsh/site-functions,fish/vendor_completions.d}
          $out/bin/formation man > $out/share/man/man1/formation.1
          $out/bin/formation completion bash > $out/share/bash-completion/completions/formation
          $out/bin/formation completion zsh > $out/share/zsh/site-functions/_formation
          $out/bin/formation completion fish > $out/share/fish/vendor_completions.d/formation.fish
        '';
        meta.mainProgram = "formation";
      };
      # The page for a phone or a browser. It serves only this computer, and
      # desktopPackage copies it beside the worker and the command it uses.
      phoneHost = pkgs.rustPlatform.buildRustPackage {
        pname = "formation-phone";
        inherit version;
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [ ./phone/Cargo.toml ./phone/Cargo.lock ./phone/src ./phone/page ./local/workbench.rs ];
        };
        cargoRoot = "phone";
        buildAndTestSubdir = "phone";
        cargoLock.lockFile = ./phone/Cargo.lock;
        meta.mainProgram = "formation-phone";
      };
      # The owner's grant for developing Formation's own worker inside the
      # workbench: the pinned toolchain's whole closure, the vendored crates
      # and the checks Formation may run on a private copy of this repository.
      # It grants no network, no credentials and nothing from a home folder.
      ownRunner = { name, vendor, extra ? [], env ? {}, patches ? "", checks }: let
        tools = with pkgs; [ cargo rustc clippy rustfmt stdenv.cc stdenv.cc.bintools python3 bash coreutils ];
      in pkgs.runCommand "formation-${name}.json" {
        __structuredAttrs = true;
        exportReferencesGraph.closure = tools ++ extra ++ [ vendor ];
        runner = {
          schema = "formation.runner/1";
          path = map (tool: "${pkgs.lib.getBin tool}/bin") (tools ++ pkgs.lib.filter (e: e ? pname && e.pname == "pkg-config-wrapper") extra);
          env = {
            CARGO_TARGET_DIR = "/cache/target";
            CARGO_NET_OFFLINE = "true";
            CARGO_TERM_COLOR = "never";
          } // env;
          files.".cargo/config.toml" = ''
            [source.crates-io]
            replace-with = "pinned"
            [source.pinned]
            directory = "${vendor}"
          '' + patches;
          inherit checks;
        };
      } ''
        ${pkgs.python3}/bin/python3 - "$NIX_ATTRS_JSON_FILE" > "$out" <<'PYTHON'
        import json, sys
        with open(sys.argv[1]) as file:
            attrs = json.load(file)
        runner = attrs["runner"]
        runner["roots"] = sorted(entry["path"] for entry in attrs["closure"])
        json.dump(runner, sys.stdout, indent=2, sort_keys=True)
        PYTHON
      '';
      cargoCheck = name: seconds: args: {
        inherit name;
        argv = [ "cargo" ] ++ args;
        cache = "kept";
        limits = { inherit seconds; memory_mib = 8192; tasks = 2048; cpus = 8; output_kib = 1024; disk_mib = 8192; };
      };
      cargoChecks = part: folder: let
        manifest = [ "--manifest-path" "${folder}/Cargo.toml" ];
      in [
        (cargoCheck "${part}-tests" 1800 ([ "test" "--locked" "--offline" ] ++ manifest))
        (cargoCheck "${part}-lint" 1800
          ([ "clippy" "--locked" "--offline" "--all-targets" ] ++ manifest ++ [ "--" "-D" "warnings" ]))
        (cargoCheck "${part}-format" 120 ([ "fmt" "--check" ] ++ manifest))
      ];
      selfRunner = ownRunner {
        name = "self-runner";
        vendor = localWorker.cargoDeps;
        checks = cargoChecks "worker" "local";
      };
      # The same for the desktop. Its three patched crates and the system
      # libraries it links come from the store. No display, GPU or window:
      # those need the checks in scripts/.
      gpuiCompat = pkgs.runCommand "formation-gpui-compat" {} ''
        cache="$PWD/crates/registry/cache/index.crates.io-1949cf8c6b5b557f"
        mkdir -p "$cache" gpui
        ${pkgs.lib.concatStringsSep "\n" (pkgs.lib.mapAttrsToList (name: path:
          ''ln -s ${path} "$cache/${name}-0.3.0.crate"'') gpuiCrates)}
        cp ${./desktop/gpui/build.sh} gpui/build.sh
        CARGO_HOME="$PWD/crates" bash gpui/build.sh prepare
        mkdir $out
        cp -R gpui/target/compat/{gpui,gpui-macros,gpui_platform_linux} $out/
      '';
      desktopRunner = let
        libraries = pkgs.lib.closePropagation nativeLibraries;
        found = pkgs.lib.makeLibraryPath nativeLibraries;
      in ownRunner {
        name = "desktop-runner";
        vendor = nativeBase.cargoDeps;
        extra = [ pkgs.pkg-config gpuiCompat ] ++ map pkgs.lib.getLib libraries ++ map pkgs.lib.getDev libraries;
        env = {
          PKG_CONFIG_PATH = pkgs.lib.makeSearchPathOutput "dev" "lib/pkgconfig" libraries;
          LD_LIBRARY_PATH = found;
          LIBRARY_PATH = found;
        };
        patches = ''
          [patch.crates-io]
          gpui.path = "${gpuiCompat}/gpui"
          gpui-macros.path = "${gpuiCompat}/gpui-macros"
          gpui_platform_linux.path = "${gpuiCompat}/gpui_platform_linux"
        '';
        checks = cargoChecks "desktop" "desktop/gpui";
      };
      notices = pkgs.runCommand "formation-native-notices" {
        nativeBuildInputs = [ pkgs.python3 ];
      } ''
        mkdir patched
        for src in ${builtins.concatStringsSep " " (builtins.attrValues gpuiCrates)}; do
          tar xzf "$src" -C patched
        done
        python3 ${./scripts/native_notices.py} "$out" ${./desktop/gpui/notices} \
          ${nativeBase.cargoDeps} ${localWorker.cargoDeps} patched
      '';
      sourceBundle = pkgs.runCommand "formation-native-source" {} ''
        mkdir -p $out/{vendor,patch-inputs}
        cp -r ${self.outPath}/. "$out/"
        cp -rL ${nativeBase.cargoDeps} "$out/vendor/gpui"
        cp -rL ${localWorker.cargoDeps} "$out/vendor/worker"
        ${pkgs.lib.concatStringsSep "
" (pkgs.lib.mapAttrsToList (name: path:
          ''cp ${path} "$out/patch-inputs/${name}-0.3.0.crate"'') gpuiCrates)}
        cp -r ${notices} "$out/third-party"
      '';
      # Display unmodified upstream assets from the package, without a runtime
      # network dependency. Keep vendor artwork out of the AGPL source tree.
      assistantIcons = let
        icon = name: url: sha256: {
          inherit name;
          path = pkgs.fetchurl { name = "formation-${name}"; inherit url sha256; };
        };
      in pkgs.linkFarm "formation-assistant-icons" [
        (icon "muse.webp" "https://muse.ai/images/landing/brand/hatch-avatar-134.webp"
          "459c9352f061b3e62921e39b60da6695a2ca99fa417b03d685bbad5436eb11d9")
        (icon "duet.svg" "https://assets.claude.com/a1dfa29eb8cc8993f5a1b91b2cc420ce3eb24179.svg"
          "00daaac88888ef3bad3ebf0b34019d7978a2f6a23a36daf50c243a067344dc63")
        (icon "iggy.webp" "https://images.ctfassets.net/8su2tbn87fck/7CWQv0rfN2pMgFb84Q2bC3/f58361d25e71dbaaf21aa91ff1ffa459/poster-iggy.webp"
          "42e1be10cafeeb9434a8d79587849d9686756d934e1cde589c080c38d5b95118")
        (icon "gemini.png" "https://www.gstatic.com/lamda/images/gemini_sparkle_4g_512_lt_f94943af3be039176192d.png"
          "5e7cfecaa53f4f65a313fe89b0f389548126544a78fad8489510c70ae641a4a1")
      ];
      desktopPackage = withIcons: nativeBase.overrideAttrs (old: {
        postInstall = old.postInstall + ''
          ln -s ${notices} "$out/share/doc/formation/third-party"
          ln -s ${localWorker}/bin/formation-local "$out/bin/formation-local"
          install -Dm755 ${./scripts/claude_profile.sh} "$out/bin/formation-claude"
          install -Dm755 ${./scripts/codex_profile.sh} "$out/bin/formation-codex"
          install -Dm755 ${./scripts/grok_profile.sh} "$out/bin/formation-grok"
          patchShebangs "$out/bin/formation-claude" "$out/bin/formation-codex" "$out/bin/formation-grok"
          # A copy, because the command looks for the worker beside itself.
          install -Dm755 ${commandLine}/bin/formation "$out/bin/formation"
          install -Dm755 ${phoneHost}/bin/formation-phone "$out/bin/formation-phone"
          cp -r --no-preserve=mode ${commandLine}/share/. "$out/share/"
          # Use the same ID as the Wayland app. Absolute commands keep the
          # desktop and worker together even when another build is on PATH.
          id=dev.alina.formation.gpui
          install -Dm644 ${./desktop/tauri/icons/icon.png} "$out/share/icons/hicolor/128x128/apps/$id.png"
          mkdir -p "$out/share/applications"
          substitute ${./packaging/formation.desktop.in} "$out/share/applications/$id.desktop" --replace-fail @BIN@ "$out/bin"
          ${pkgs.desktop-file-utils}/bin/desktop-file-validate "$out/share/applications/$id.desktop"
          install -Dm644 ${./desktop/gpui/fonts/Inter-LICENSE.txt} "$out/share/doc/formation/fonts/Inter-LICENSE.txt"
          install -Dm644 ${./desktop/gpui/fonts/JetBrainsMono-LICENSE.txt} "$out/share/doc/formation/fonts/JetBrainsMono-LICENSE.txt"
          mkdir -p "$out/share/formation"
          cp -R ${./local/iphone} "$out/share/formation/PocketCheck"
          hosts="$out/share/formation/hosts/formation_controls"
          mkdir -p "$hosts"
          install -m644 ${./scripts/formation_controls/__init__.py} "$hosts/__init__.py"
          install -m644 ${./scripts/formation_controls/control_host.py} "$hosts/control_host.py"
          install -m644 ${./scripts/formation_controls/wearable_host.py} "$hosts/wearable_host.py"
          install -m644 ${./scripts/formation_controls/dictation.py} "$hosts/dictation.py"
          ${pkgs.lib.optionalString withIcons ''
            ln -s ${assistantIcons} "$out/share/formation/assistant-icons"
            install -Dm644 ${./desktop/gpui/ARTWORK.md} "$out/share/doc/formation/ARTWORK.md"
          ''}
        '';
        preBuild = ''
          mkdir -p local
          cp ${./local/protocol.rs} local/protocol.rs
          cp ${./local/develop.rs} local/develop.rs
          cp ${./local/goals.rs} local/goals.rs
          cp ${./local/cloud.rs} local/cloud.rs
          cp ${./local/task.rs} local/task.rs
          cp ${./local/interaction.rs} local/interaction.rs
          cp ${./local/control_socket.rs} local/control_socket.rs
          cp ${./local/workbench.rs} local/workbench.rs
          cp -R ${./desktop/gpui/src} desktop/gpui/src
          cp -R ${./desktop/gpui/fonts} desktop/gpui/fonts
          cp -R ${./desktop/gpui/icons} desktop/gpui/icons
          cp -Rp ${nativeDeps} target
          chmod -R u+w target
          # The Nix store normalizes mtimes, while Cargo checks vendored source mtimes.
          touch deps-built
          find target -exec touch -r deps-built {} +
          # The placeholder and the Nix source can have equal timestamps.
          cargo clean --manifest-path desktop/gpui/Cargo.toml --target-dir target -p formation-gpui --target x86_64-unknown-linux-gnu --release --offline
        '';
      });
      native = desktopPackage true;
      # Separate opt-in build. The ordinary desktop never fetches a speech model.
      speechModel = pkgs.fetchurl {
        name = "ggml-tiny.en.bin";
        url = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin";
        hash = "sha256-kh5M+Ghv3Zk9zQgaXaW2w2W/3hFi5ysI11rHUomSCx8=";
      };
      modelLicense = pkgs.fetchurl {
        name = "v20250625-LICENSE";
        url = "https://raw.githubusercontent.com/openai/whisper/v20250625/LICENSE";
        hash = "sha256-tdZaWQYOaMT/lA4e3fpvlLLWj99Y7X9N1XchyZfjXp0=";
      };
      decoderLicense = pkgs.fetchurl {
        name = "v1.9.5-LICENSE";
        url = "https://raw.githubusercontent.com/ggml-org/whisper.cpp/v1.9.5/LICENSE";
        hash = "sha256-lPKbvtaiLDW5ksXG6/DnyS8TuDa5Dzb0YcnPLw8dAQ0=";
      };
      speechRoots = pkgs.runCommand "formation-speech-roots" {
        __structuredAttrs = true;
        exportReferencesGraph.speech = [ pkgs.whisper-cpp speechModel ];
      } ''
        ${pkgs.python3}/bin/python3 - "$NIX_ATTRS_JSON_FILE" > "$out" <<'PYTHON'
        import json, sys
        with open(sys.argv[1]) as file:
            for path in sorted(entry["path"] for entry in json.load(file)["speech"]):
                print(path)
        PYTHON
      '';
      # A small synthesizer that reads results aloud. Only its sound is used, so
      # the players and extra voices it can bring are left out.
      reader = pkgs.espeak-ng.override {
        mbrolaSupport = false;
        pcaudiolibSupport = false;
        sonicSupport = false;
      };
      readerRoots = pkgs.runCommand "formation-reader-roots" {
        __structuredAttrs = true;
        exportReferencesGraph.reader = [ reader ];
      } ''
        ${pkgs.python3}/bin/python3 - "$NIX_ATTRS_JSON_FILE" > "$out" <<'PYTHON'
        import json, sys
        with open(sys.argv[1]) as file:
            for path in sorted(entry["path"] for entry in json.load(file)["reader"]):
                print(path)
        PYTHON
      '';
      voice = native.overrideAttrs (old: {
        FORMATION_READER = "${reader}/bin/espeak-ng";
        FORMATION_READER_PLAYER = "${pkgs.pipewire}/bin/pw-play";
        FORMATION_READER_ROOTS = readerRoots;
        FORMATION_SPEECH_MODEL = speechModel;
        FORMATION_SPEECH_DECODER = "${pkgs.whisper-cpp}/bin/whisper-cli";
        FORMATION_SPEECH_RECORDER = "${pkgs.pipewire}/bin/pw-record";
        FORMATION_SPEECH_BWRAP = "${pkgs.bubblewrap}/bin/bwrap";
        FORMATION_SPEECH_ROOTS = speechRoots;
        postInstall = old.postInstall + ''
          install -Dm644 ${modelLicense} "$out/share/doc/formation/speech/whisper-LICENSE"
          install -Dm644 ${decoderLicense} "$out/share/doc/formation/speech/whisper-cpp-LICENSE"
          install -Dm644 ${reader.src}/COPYING "$out/share/doc/formation/speech/espeak-ng-COPYING"
        '';
      });
      # Hold a pointer on the private Sway seat while swaymsg drives the walkthrough.
      testPointer = pkgs.runCommand "formation-test-pointer" {
        nativeBuildInputs = [ pkgs.stdenv.cc pkgs.pkg-config pkgs.wayland-scanner ];
        buildInputs = [ pkgs.wayland ];
      } ''
        xml=(${nativeBase.cargoDeps}/wayland-protocols-wlr-*/wlr-protocols/unstable/wlr-virtual-pointer-unstable-v1.xml)
        wayland-scanner client-header "$xml" pointer.h
        wayland-scanner private-code "$xml" protocol.c
        mkdir -p "$out/bin"
        $CC -I. ${./scripts/test-pointer.c} protocol.c $(pkg-config --cflags --libs wayland-client) -o "$out/bin/formation-test-pointer"
        # Private two-display timing fixture. This helper takes an inherited
        # Wayland socket and reports pattern counts, with no image output.
        xml=(${nativeBase.cargoDeps}/wayland-protocols-wlr-*/wlr-protocols/unstable/wlr-screencopy-unstable-v1.xml)
        wayland-scanner client-header "$xml" sample.h
        wayland-scanner private-code "$xml" sample.c
        $CC -Wall -Werror -I. ${./scripts/test-paint.c} sample.c $(pkg-config --cflags --libs wayland-client) -o "$out/bin/formation-test-paint"
      '';
      # Loaded into the worker by check_week.py and by nothing else.
      testFault = pkgs.runCommand "formation-test-fault" {
        nativeBuildInputs = [ pkgs.stdenv.cc ];
      } ''
        mkdir -p "$out"
        $CC -Wall -Werror -O1 -shared -fPIC ${./scripts/test-fault.c} -o "$out/fault.so"
      '';
      preview = pkgs.runCommand "formation-desktop-${version}" {
        nativeBuildInputs = [ pkgs.makeWrapper ];
        meta.mainProgram = "formation-desktop";
      } ''
        mkdir -p $out/{bin,desktop/electron,ui,share/doc/formation}
        cp ${./desktop/electron}/*.cjs $out/desktop/electron/
        ln -s ${renderer} $out/ui/dist
        ln -s ${engine}/bin/formation $out/desktop/electron/formation-engine
        cp ${./LICENSE} $out/share/doc/formation/LICENSE
        makeWrapper ${pkgs.electron}/bin/electron $out/bin/formation-desktop \
          --add-flags "$out/desktop/electron/main.cjs"
      '';
    in {
      packages.${system} = {
        inherit engine renderer voice;
        default = native;
        electron = preview;
        inherit native notices;
        native-without-artwork = desktopPackage false;
        # Opt-in qualification fixture for a private, hardware-free PipeWire graph.
        # Keep the example waveform and the session manager out of the app.
        voice-test-tools = pkgs.runCommand "formation-voice-test-tools" {
          sample = pkgs.fetchurl {
            name = "public-speech.wav";
            url = "https://raw.githubusercontent.com/ggml-org/whisper.cpp/v1.9.5/samples/jfk.wav";
            hash = "sha256-Wd+5pKyzb+Kir/wUusvuKSD/Q1yxPMMUoIwT9munhg4=";
          };
        } ''
          mkdir -p "$out/bin"
          ln -s "$sample" "$out/public-speech.wav"
          ln -s ${pkgs.bash}/bin/bash "$out/bin/bash"
          ln -s ${pkgs.coreutils}/bin/env "$out/bin/env"
          ln -s ${pkgs.coreutils}/bin/cat "$out/bin/cat"
          ln -s ${pkgs.lib.getBin pkgs.util-linuxMinimal}/bin/unshare "$out/bin/unshare"
          ln -s ${pkgs.dbus}/bin/dbus-run-session "$out/bin/dbus-run-session"
          ln -s ${pkgs.dbus}/bin/dbus-daemon "$out/bin/dbus-daemon"
          ln -s ${pkgs.dbus}/share/dbus-1/session.conf "$out/session.conf"
          ln -s ${pkgs.wireplumber}/bin/wireplumber "$out/bin/wireplumber"
          for prog in pipewire pw-link pw-dump pw-play pw-record pw-cli; do
            ln -s "${pkgs.pipewire}/bin/$prog" "$out/bin/$prog"
          done
          test -s "$out/session.conf" && test -x "$out/bin/wireplumber"
        '';
        source-bundle = sourceBundle;
        local-worker = localWorker;
        command-line = commandLine;
        phone = phoneHost;
        self-runner = selfRunner;
        desktop-runner = desktopRunner;
        # Linux only. No Apple SDK, credentials, network or remote execution.
        pocket-check = pkgs.runCommand "formation-pocket-check" {
          nativeBuildInputs = [ pkgs.swift pkgs.rubyPackages.xcodeproj pkgs.python3 ];
        } ''
          export HOME="$TMPDIR/home"
          mkdir -p "$HOME" scripts local
          cp -r ${./local/iphone} local/iphone
          cp -r ${./local/iphone-check} local/iphone-check
          cp ${./scripts/check_pocket_check.sh} scripts/check_pocket_check.sh
          cp ${./scripts/check_pocket_check.py} scripts/check_pocket_check.py
          bash scripts/check_pocket_check.sh > "$out" || { cat "$out"; exit 1; }
          cat "$out"
        '';
        ollama = pkgs.ollama;
        # Optional importer only. The desktop and local worker do not depend on PyTorch.
        qwen-converter = let
          python = pkgs.python3.withPackages (ps: with ps; [
            gguf torch transformers safetensors sentencepiece protobuf
          ]);
          source = pkgs.python3Packages.gguf.src;
        in pkgs.writeShellScriptBin "formation-convert" ''
          export HF_HUB_OFFLINE=1 OMP_NUM_THREADS=4
          exec ${python}/bin/python3 -B ${source}/convert_hf_to_gguf.py "$1" --outtype bf16 --outfile "$2"
        '';
        accessibility-tools = pkgs.buildEnv {
          name = "formation-atspi-tools";
          paths = with pkgs; [
            orca at-spi2-core glib espeak-ng
            (python3.withPackages (ps: [ ps.dbus-python ]))
          ];
          ignoreCollisions = true;
        };
        # Host substitutes for the offline, clean-root packaging check only.
        # Keep the compositor and these dependencies out of the desktop closure.
        isolation-tools = pkgs.runCommand "formation-isolation-tools" {} ''
          mkdir -p "$out/bin"
          ln -s ${pkgs.bubblewrap}/bin/bwrap "$out/bin/bwrap"
          ln -s ${pkgs.dejavu_fonts}/share/fonts "$out/fonts"
          ln -s ${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.x86_64.json "$out/driver.json"
          test -s "$out/driver.json"
        '';
        bench-tools = pkgs.buildEnv {
          name = "formation-bench-tools";
          paths = with pkgs; [ sway-unwrapped grim wtype wl-clipboard testPointer python3 ];
          pathsToLink = [ "/bin" ];
          postBuild = ''
            # The frozen router replay runs Cargo with an empty home, offline.
            ln -s ${localWorker.cargoDeps} "$out/worker-crates"
            ln -s ${testFault}/fault.so "$out/fault.so"
            echo '${pkgs.lib.makeLibraryPath nativeLibraries}:/run/opengl-driver/lib' > "$out/gpui-library-path"
          '';
        };
      };
      nixosModules.default = import ./packaging/nix/module.nix {
        packages = self.packages;
        place = package: { environment.systemPackages = [ package ]; };
      };
      homeModules.default = import ./packaging/nix/module.nix {
        packages = self.packages;
        place = package: { home.packages = [ package ]; };
      };
      checks.${system} = {
        inherit engine renderer native localWorker commandLine phoneHost;
        # A clean NixOS machine with the module, a Wayland session and no network.
        installed = import ./packaging/nix/test.nix { inherit pkgs; formation = self; };
      };
      devShells.${system}.default = pkgs.mkShell {
        packages = with pkgs; [
          rustc cargo rustfmt clippy pkg-config nodejs_22 electron chromium
          webkitgtk_4_1 gtk3 libsoup_3 glib-networking prefetch-npm-deps
          wayland libxkbcommon vulkan-loader fontconfig freetype libglvnd
        ];
        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath nativeLibraries + ":/run/opengl-driver/lib";
        CHROMIUM = "${pkgs.chromium}/bin/chromium";
      };
    };
}
