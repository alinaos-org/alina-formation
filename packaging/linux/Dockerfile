# The download for ordinary Linux. Built against glibc 2.35, so one file runs
# on Ubuntu 22.04, Debian 12, Fedora 36 and anything newer. Graphics drivers,
# fonts and the Wayland libraries come from the computer it runs on.
#
#   packaging/linux/build.sh        writes the archives to dist/

FROM alpine:3.22@sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f AS tools
RUN apk add --no-cache build-base linux-headers meson pkgconf libcap-dev libcap-static zlib-dev zlib-static xz bash
WORKDIR /src
ADD --checksum=sha256:f0b0bf89264b9bd2e1c640363e7529643989da76281600473c50745cd34a607f \
  https://www.kernel.org/pub/software/scm/git/git-2.56.1.tar.xz ./
ADD --checksum=sha256:b5cdc362b4bbe8906318ec68418de1fb050a8c6701534a81c0e94088ad74c22e \
  https://github.com/containers/bubblewrap/archive/refs/tags/v0.13.1.tar.gz bubblewrap-0.13.1.tar.gz
ADD --checksum=sha256:fbd62a100ab7bb8746ba0661255c3c48185b1e9021507c624da01fbc696330ec \
  https://cdn.kernel.org/pub/linux/utils/util-linux/v2.42/util-linux-2.42.4.tar.xz ./
ARG JOBS=4
# One static program with the built-in commands only: no network transport, no
# scripts and no helper programs. The worker mounts it alone at /formation/git.
RUN tar xf git-2.56.1.tar.xz && cd git-2.56.1 \
  && make -j"$JOBS" git CFLAGS="-O2 -Wall" LDFLAGS=-static prefix=/formation gitexecdir=/formation/git \
    NO_RUST=1 NO_CURL=1 NO_EXPAT=1 NO_OPENSSL=1 NO_GETTEXT=1 NO_TCLTK=1 NO_PERL=1 NO_PYTHON=1 NO_REGEX=NeedsStartEnd \
  && install -Dsm755 git /out/libexec/git/git \
  && install -Dm644 COPYING /out/notices/git/COPYING
RUN tar xf bubblewrap-0.13.1.tar.gz && cd bubblewrap-0.13.1 \
  && meson setup build --buildtype=release -Dc_link_args=-static -Dprefer_static=true \
    -Dselinux=disabled -Dman=disabled -Dtests=false -Dbash_completion=disabled -Dzsh_completion=disabled \
  && ninja -C build -j "$JOBS" bwrap \
  && install -Dsm755 build/bwrap /out/libexec/bwrap \
  && install -Dm644 COPYING.LIB /out/notices/bubblewrap/COPYING.LIB
RUN tar xf util-linux-2.42.4.tar.xz && cd util-linux-2.42.4 \
  && ./configure --disable-all-programs --disable-shared --disable-nls --enable-unshare --enable-static-programs=unshare >/dev/null \
  && make -j"$JOBS" unshare.static \
  && install -Dsm755 unshare.static /out/libexec/unshare \
  && install -Dm644 COPYING /out/notices/util-linux/COPYING
RUN mkdir -p /out/source && cp *.tar.* /out/source/

FROM ubuntu:22.04@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f AS build
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl gcc g++ make cmake pkg-config \
    libwayland-dev libxkbcommon-dev libfontconfig-dev libfreetype-dev
ADD --checksum=sha256:20a06e644b0d9bd2fbdbfd52d42540bdde820ea7df86e92e533c073da0cdd43c \
  https://static.rust-lang.org/rustup/archive/1.28.2/x86_64-unknown-linux-gnu/rustup-init /tmp/rustup-init
ENV RUSTUP_HOME=/rust CARGO_HOME=/cargo PATH=/cargo/bin:/usr/bin:/bin
# The same compiler as the Nix package.
RUN chmod +x /tmp/rustup-init && /tmp/rustup-init -y --no-modify-path --profile minimal --default-toolchain 1.99.1
ARG JOBS=4
ENV CARGO_BUILD_JOBS=$JOBS
WORKDIR /formation
COPY local local
RUN cargo build --release --locked --manifest-path local/Cargo.toml && strip local/target/release/formation-local
COPY cli cli
RUN cargo build --release --locked --manifest-path cli/Cargo.toml && strip cli/target/release/formation \
  && mkdir -p /help/man/man1 /help/bash-completion/completions /help/zsh/site-functions /help/fish/vendor_completions.d \
  && cli/target/release/formation man > /help/man/man1/formation.1 \
  && cli/target/release/formation completion bash > /help/bash-completion/completions/formation \
  && cli/target/release/formation completion zsh > /help/zsh/site-functions/_formation \
  && cli/target/release/formation completion fish > /help/fish/vendor_completions.d/formation.fish
COPY phone phone
RUN cargo build --release --locked --manifest-path phone/Cargo.toml && strip phone/target/release/formation-phone
COPY examples examples
COPY engine engine
COPY desktop/gpui/build.sh desktop/gpui/Cargo.toml desktop/gpui/Cargo.lock desktop/gpui/
# Compile the graphics libraries before the sources that change every day.
RUN mkdir -p desktop/gpui/src && echo 'fn main() {}' > desktop/gpui/src/main.rs \
  && bash desktop/gpui/build.sh build --release --locked
COPY desktop/gpui/fonts desktop/gpui/fonts
COPY desktop/gpui/icons desktop/gpui/icons
COPY desktop/gpui/src desktop/gpui/src
RUN touch desktop/gpui/src/main.rs && bash desktop/gpui/build.sh build --release --locked \
  && strip desktop/gpui/target/release/formation-gpui
# Every locked crate, for the notices and the source archive.
RUN cargo fetch --locked --manifest-path local/Cargo.toml && cargo fetch --locked --manifest-path cli/Cargo.toml \
  && cargo fetch --locked --manifest-path phone/Cargo.toml && bash desktop/gpui/build.sh fetch --locked

FROM alpine:3.22@sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f AS package
RUN apk add --no-cache python3 tar xz bash desktop-file-utils
ARG VERSION
ARG REVISION=unknown
WORKDIR /formation
COPY . .
COPY --from=build /cargo/registry/src /crates/src
COPY --from=build /cargo/registry/cache /crates/cache
COPY --from=build /formation/desktop/gpui/target/compat /crates/compat
COPY --from=build /formation/local/target/release/formation-local /built/
COPY --from=build /formation/cli/target/release/formation /built/
COPY --from=build /formation/phone/target/release/formation-phone /built/
COPY --from=build /help /built/help
COPY --from=build /formation/desktop/gpui/target/release/formation-gpui /built/formation-desktop
COPY --from=tools /out /tools
RUN packaging/linux/package.sh "$VERSION" "$REVISION" /dist

FROM scratch
COPY --from=package /dist /
