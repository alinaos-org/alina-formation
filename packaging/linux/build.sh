#!/usr/bin/env bash
# Build the Linux download from the files Git tracks. Needs Docker with BuildKit.
#   packaging/linux/build.sh [OUTPUT]        JOBS=4 limits the compilers.
set -euo pipefail
cd "$(dirname "$0")/../.."
out=${1:-dist}
version=$(python3 scripts/release.py version)
revision=$(git rev-parse HEAD)
git diff --quiet HEAD -- || revision="$revision with uncommitted changes"
git ls-files -z | tar --null --files-from=- --create |
  docker buildx build --progress=plain -f packaging/linux/Dockerfile \
    --build-arg "VERSION=$version" --build-arg "REVISION=$revision" --build-arg "JOBS=${JOBS:-4}" \
    ${BUILD_FLAGS:-} --output "type=local,dest=$out" -
ls -lh "$out"
