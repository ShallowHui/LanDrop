#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

HOST_TARGET="$(rustc -vV | awk '/^host:/ {print $2}')"
REQ_TARGET="${1:-$HOST_TARGET}"
TARGET_ARG=""
BUILT_BIN="target/release/lan-drop"

# Bug 修复：Packager.toml 中固定的 `binaries-dir = "./target/release"` 优先级高于 CLI `--binaries-dir`。
# 在 Apple Silicon 本机原生构建时直接输出到 target/release；若显式传入非本机目标则先同步产物到
# target/release/lan-drop，避免 cargo-packager 找不到二进制文件（os error 2）。
if [[ "$REQ_TARGET" != "$HOST_TARGET" ]]; then
  TARGET_ARG="--target $REQ_TARGET"
  BUILT_BIN="target/$REQ_TARGET/release/lan-drop"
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

echo "==> [3/4] 编译 macOS Apple Silicon Release 优化版本 ($REQ_TARGET)..."
# shellcheck disable=SC2086
cargo build --release $TARGET_ARG

if [[ "$BUILT_BIN" != "target/release/lan-drop" ]]; then
  mkdir -p target/release
  cp "$BUILT_BIN" target/release/lan-drop
fi

echo "==> [4/4] 打包 macOS .dmg 安装镜像（含内置 Ad-hoc 签名）..."
rm -f dist/*.dmg
# shellcheck disable=SC2086
cargo packager --release --formats dmg $TARGET_ARG

# 统一将产物文件名规范为 LanDrop_<version>_aarch64.dmg（与 Windows 安装包命名保持一致）
shopt -s nullglob
for f in dist/lan-drop_*.dmg; do
  mv -f "$f" "dist/LanDrop_${f#dist/lan-drop_}"
done
shopt -u nullglob

echo "打包完成，产物清单："
ls -lh dist/*.dmg
