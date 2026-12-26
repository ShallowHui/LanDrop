#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

TARGET_ARG=""
BINARIES_DIR="target/release"
if [[ "${1:-}" != "" ]]; then
  TARGET_ARG="--target $1"
  BINARIES_DIR="target/$1/release"
fi

echo "==> [1/4] 检查多规格球形金色魔晶石图标资产..."
if [[ ! -f "assets/icons/icon.icns" ]]; then
  cargo run --example gen_icons
fi

echo "==> [2/4] 检查 cargo-packager 是否已安装..."
if ! command -v cargo-packager >/dev/null 2>&1; then
  echo "未找到 cargo-packager，请先执行: cargo install cargo-packager --locked" >&2
  exit 1
fi

echo "==> [3/4] 编译 macOS Release 优化版本..."
# shellcheck disable=SC2086
cargo build --release $TARGET_ARG

echo "==> [4/4] 打包 macOS .dmg 安装镜像（含内置 Ad-hoc 签名）..."
# shellcheck disable=SC2086
cargo packager --release --formats dmg --binaries-dir "$BINARIES_DIR" $TARGET_ARG

echo "打包完成，产物清单："
ls -lh dist/*.dmg
