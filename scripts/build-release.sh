#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="${REPO_ROOT}/dist/linux"
PKGBUILD_SRC="${REPO_ROOT}/packaging/arch/PKGBUILD"

# На Arch/CachyOS новый binutils (RELR) может вызывать сбой strip внутри linuxdeploy для AppImage
export NO_STRIP="${NO_STRIP:-true}"

cd "${REPO_ROOT}"

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' src-tauri/Cargo.toml | head -n 1)"
VERSION="${VERSION:-1.0.0}"

echo "==> [1/3] Сборка Tauri-бандлов (deb, appimage) для Void Launcher v${VERSION}..."
if command -v cargo-tauri >/dev/null 2>&1; then
  cargo tauri build --bundles deb,appimage --config src-tauri/tauri.conf.json
else
  npx tauri build --bundles deb,appimage --config src-tauri/tauri.conf.json
fi

BUNDLE_ROOT="${REPO_ROOT}/target/release/bundle"
if [[ ! -d "${BUNDLE_ROOT}" && -d "${REPO_ROOT}/src-tauri/target/release/bundle" ]]; then
  BUNDLE_ROOT="${REPO_ROOT}/src-tauri/target/release/bundle"
fi

mkdir -p "${DIST_DIR}"

echo "==> [2/3] Копирование .deb и .AppImage в dist/linux/..."
DEB_FILE="$(find "${BUNDLE_ROOT}/deb" -maxdepth 1 -type f -name '*.deb' 2>/dev/null | head -n 1 || true)"
APPIMAGE_FILE="$(find "${BUNDLE_ROOT}/appimage" -maxdepth 1 -type f -name '*.AppImage' 2>/dev/null | head -n 1 || true)"

if [[ -n "${DEB_FILE}" ]]; then
  cp -f "${DEB_FILE}" "${DIST_DIR}/"
fi
if [[ -n "${APPIMAGE_FILE}" ]]; then
  cp -f "${APPIMAGE_FILE}" "${DIST_DIR}/"
fi

if command -v makepkg >/dev/null 2>&1 && [[ -n "${DEB_FILE}" && -f "${PKGBUILD_SRC}" ]]; then
  echo "==> [3/3] Сборка Arch/CachyOS пакета (.pkg.tar.zst) через makepkg..."
  WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/void-arch-pkg.XXXXXX")"
  trap 'rm -rf "${WORK_DIR}"' EXIT

  cp "${PKGBUILD_SRC}" "${WORK_DIR}/PKGBUILD"
  sed -i "s/^pkgver=.*/pkgver=${VERSION}/" "${WORK_DIR}/PKGBUILD"
  cp "${DEB_FILE}" "${WORK_DIR}/void-launcher_${VERSION}_amd64.deb"

  (
    cd "${WORK_DIR}"
    if ! makepkg -Cf; then
      echo "Предупреждение: повторная сборка пакета с --nodeps (отсутствуют runtime-зависимости на хосте)..." >&2
      makepkg -Cf --nodeps
    fi
  )

  for pkg in "${WORK_DIR}"/*.pkg.tar.*; do
    if [[ -f "${pkg}" ]]; then
      cp -f "${pkg}" "${DIST_DIR}/"
    fi
  done
else
  echo "==> [3/3] Пропуск генерации .pkg.tar.zst (makepkg или .deb не найдены)."
fi

echo ""
echo "Релизные артефакты Linux (${DIST_DIR}):"
ls -lh "${DIST_DIR}"
if command -v sha256sum >/dev/null 2>&1; then
  echo ""
  echo "SHA256:"
  (cd "${DIST_DIR}" && sha256sum *)
fi
