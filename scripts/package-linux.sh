#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

PKG_NAME="ferrumdb"
VERSION="$(sed -nE 's/^version\s*=\s*"([^"]+)"/\1/p' "$ROOT_DIR/Cargo.toml" | head -n 1)"
VERSION="${VERSION:-0.1.1}"
ARCH_UNAME="$(uname -m)"
case "$ARCH_UNAME" in
  x86_64)  DEB_ARCH="amd64"; RPM_ARCH="x86_64"; ARCH_PKG="x86_64" ;;
  aarch64) DEB_ARCH="arm64"; RPM_ARCH="aarch64"; ARCH_PKG="aarch64" ;;
  *)       DEB_ARCH="$ARCH_UNAME"; RPM_ARCH="$ARCH_UNAME"; ARCH_PKG="$ARCH_UNAME" ;;
esac

OUT_DIR="$ROOT_DIR/dist"
SKIP_BUILD=0
TARGETS="all"

for arg in "$@"; do
  case "$arg" in
    --skip-build) SKIP_BUILD=1 ;;
    --only=*)     TARGETS="${arg#*=}" ;;
    --out=*)      OUT_DIR="${arg#*=}" ;;
    -h|--help)
      cat <<'EOF'
Uso: ./scripts/package-linux.sh [opções]

Gera pacotes Linux em ./dist para as principais distribuições:
  - tar.gz   (portátil para qualquer distro Linux)
  - deb      (Debian, Ubuntu, Linux Mint, Pop!_OS — requer dpkg-deb)
  - rpm      (Fedora, RHEL, Rocky, openSUSE — requer rpmbuild)
  - arch     (Arch Linux, Manjaro, EndeavourOS — gera PKGBUILD + .pkg.tar.zst via makepkg)

Opções:
  --skip-build       Usa os binários já compilados em target/release/
  --only=LISTA       Lista separada por vírgula: tar,deb,rpm,arch (padrão: all)
  --out=DIR          Diretório de saída (padrão: ./dist)
  -h, --help         Exibe esta ajuda
EOF
      exit 0
      ;;
    *)
      echo "Opção desconhecida: $arg" >&2
      exit 1
      ;;
  esac
done

want_target() {
  [[ "$TARGETS" == "all" ]] || [[ ",$TARGETS," == *",$1,"* ]]
}

if [[ "$SKIP_BUILD" -eq 0 ]]; then
  "$ROOT_DIR/scripts/build-release.sh"
fi

UI_BIN="$ROOT_DIR/target/release/ferrumdb-ui"
CLI_BIN="$ROOT_DIR/target/release/ferrumdb-cli"
if [[ ! -x "$UI_BIN" || ! -x "$CLI_BIN" ]]; then
  echo "Erro: binários não encontrados em target/release/. Execute ./scripts/build-release.sh primeiro." >&2
  exit 1
fi

ICON_SVG="$ROOT_DIR/assets/icons/ferrumdb.svg"
ICON_PNG="$ROOT_DIR/assets/icons/ferrumdb.png"
if [[ ! -f "$ICON_SVG" || ! -f "$ICON_PNG" ]]; then
  echo "Erro: ícones não encontrados em assets/icons/." >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

DESKTOP_FILE_CONTENT="[Desktop Entry]
Name=FerrumDB
Comment=Cliente SQL e gerenciador de banco de dados em Rust
Exec=/usr/bin/ferrumdb-ui
Icon=ferrumdb
Terminal=false
Type=Application
Categories=Development;Database;
StartupNotify=true
StartupWMClass=ferrumdb-ui
"

# 1. Tarball portátil (.tar.gz)
if want_target "tar"; then
  echo "==> Gerando pacote portátil (.tar.gz)..."
  TAR_STAGE="$WORK_DIR/${PKG_NAME}-${VERSION}-linux-${ARCH_PKG}"
  mkdir -p "$TAR_STAGE/bin" "$TAR_STAGE/share/applications" \
    "$TAR_STAGE/share/icons/hicolor/scalable/apps" \
    "$TAR_STAGE/share/icons/hicolor/256x256/apps"
  cp "$UI_BIN" "$CLI_BIN" "$TAR_STAGE/bin/"
  cp "$ICON_SVG" "$TAR_STAGE/share/icons/hicolor/scalable/apps/${PKG_NAME}.svg"
  cp "$ICON_PNG" "$TAR_STAGE/share/icons/hicolor/256x256/apps/${PKG_NAME}.png"
  printf '%s' "$DESKTOP_FILE_CONTENT" > "$TAR_STAGE/share/applications/${PKG_NAME}.desktop"
  sed -i 's|Exec=/usr/bin/ferrumdb-ui|Exec=ferrumdb-ui|' "$TAR_STAGE/share/applications/${PKG_NAME}.desktop"
  cat > "$TAR_STAGE/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
PREFIX="${1:-$HOME/.local}"
mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" \
  "$PREFIX/share/icons/hicolor/scalable/apps" \
  "$PREFIX/share/icons/hicolor/256x256/apps"
cp bin/ferrumdb-ui bin/ferrumdb-cli "$PREFIX/bin/"
chmod 755 "$PREFIX/bin/ferrumdb-ui" "$PREFIX/bin/ferrumdb-cli"
cp share/icons/hicolor/scalable/apps/ferrumdb.svg "$PREFIX/share/icons/hicolor/scalable/apps/ferrumdb.svg"
cp share/icons/hicolor/256x256/apps/ferrumdb.png "$PREFIX/share/icons/hicolor/256x256/apps/ferrumdb.png"
sed "s|Exec=ferrumdb-ui|Exec=$PREFIX/bin/ferrumdb-ui|" share/applications/ferrumdb.desktop > "$PREFIX/share/applications/ferrumdb.desktop"
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$PREFIX/share/icons/hicolor" >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
fi
echo "FerrumDB instalado em $PREFIX/bin"
EOF
  chmod +x "$TAR_STAGE/install.sh"
  TAR_OUT="$OUT_DIR/${PKG_NAME}-${VERSION}-linux-${ARCH_PKG}.tar.gz"
  tar -C "$WORK_DIR" -czf "$TAR_OUT" "${PKG_NAME}-${VERSION}-linux-${ARCH_PKG}"
  echo "    -> $TAR_OUT"
fi

# 2. Pacote Debian / Ubuntu (.deb)
if want_target "deb"; then
  if command -v dpkg-deb >/dev/null 2>&1; then
    echo "==> Gerando pacote .deb (Debian/Ubuntu)..."
    DEB_STAGE="$WORK_DIR/deb"
    mkdir -p "$DEB_STAGE/DEBIAN" "$DEB_STAGE/usr/bin" "$DEB_STAGE/usr/share/applications" \
      "$DEB_STAGE/usr/share/icons/hicolor/scalable/apps" \
      "$DEB_STAGE/usr/share/icons/hicolor/256x256/apps"
    cp "$UI_BIN" "$CLI_BIN" "$DEB_STAGE/usr/bin/"
    chmod 755 "$DEB_STAGE/usr/bin/ferrumdb-ui" "$DEB_STAGE/usr/bin/ferrumdb-cli"
    cp "$ICON_SVG" "$DEB_STAGE/usr/share/icons/hicolor/scalable/apps/${PKG_NAME}.svg"
    cp "$ICON_PNG" "$DEB_STAGE/usr/share/icons/hicolor/256x256/apps/${PKG_NAME}.png"
    printf '%s' "$DESKTOP_FILE_CONTENT" > "$DEB_STAGE/usr/share/applications/${PKG_NAME}.desktop"
    cat > "$DEB_STAGE/DEBIAN/control" <<EOF
Package: ${PKG_NAME}
Version: ${VERSION}
Section: database
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: Márcio D. Carvalho <marciodc@gmail.com>
Description: FerrumDB - Cliente SQL e gerenciador de bancos de dados
 Cliente SQL multi-banco (PostgreSQL, MySQL/MariaDB, SQLite) escrito em Rust com GPUI.
EOF
    DEB_OUT="$OUT_DIR/${PKG_NAME}_${VERSION}_${DEB_ARCH}.deb"
    dpkg-deb --build --root-owner-group "$DEB_STAGE" "$DEB_OUT" >/dev/null
    echo "    -> $DEB_OUT"
  else
    echo "==> [AVISO] dpkg-deb não encontrado; pulando pacote .deb."
  fi
fi

# 3. Pacote Fedora / RHEL / openSUSE (.rpm)
if want_target "rpm"; then
  if command -v rpmbuild >/dev/null 2>&1; then
    echo "==> Gerando pacote .rpm (Fedora/RHEL/openSUSE)..."
    RPM_TOP="$WORK_DIR/rpmbuild"
    mkdir -p "$RPM_TOP"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
    cp "$UI_BIN" "$CLI_BIN" "$RPM_TOP/SOURCES/"
    cp "$ICON_SVG" "$RPM_TOP/SOURCES/${PKG_NAME}.svg"
    cp "$ICON_PNG" "$RPM_TOP/SOURCES/${PKG_NAME}.png"
    printf '%s' "$DESKTOP_FILE_CONTENT" > "$RPM_TOP/SOURCES/${PKG_NAME}.desktop"
    cat > "$RPM_TOP/SPECS/${PKG_NAME}.spec" <<EOF
Name:           ${PKG_NAME}
Version:        ${VERSION}
Release:        1%{?dist}
Summary:        Cliente SQL e gerenciador de bancos de dados em Rust
License:        GPL-3.0
BuildArch:      ${RPM_ARCH}

%description
Cliente SQL multi-banco (PostgreSQL, MySQL/MariaDB, SQLite) escrito em Rust com GPUI.

%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share/applications \
  %{buildroot}/usr/share/icons/hicolor/scalable/apps \
  %{buildroot}/usr/share/icons/hicolor/256x256/apps
install -m 755 %{_sourcedir}/ferrumdb-ui %{buildroot}/usr/bin/ferrumdb-ui
install -m 755 %{_sourcedir}/ferrumdb-cli %{buildroot}/usr/bin/ferrumdb-cli
install -m 644 %{_sourcedir}/${PKG_NAME}.desktop %{buildroot}/usr/share/applications/${PKG_NAME}.desktop
install -m 644 %{_sourcedir}/${PKG_NAME}.svg %{buildroot}/usr/share/icons/hicolor/scalable/apps/${PKG_NAME}.svg
install -m 644 %{_sourcedir}/${PKG_NAME}.png %{buildroot}/usr/share/icons/hicolor/256x256/apps/${PKG_NAME}.png

%files
/usr/bin/ferrumdb-ui
/usr/bin/ferrumdb-cli
/usr/share/applications/${PKG_NAME}.desktop
/usr/share/icons/hicolor/scalable/apps/${PKG_NAME}.svg
/usr/share/icons/hicolor/256x256/apps/${PKG_NAME}.png
EOF
    rpmbuild --define "_topdir $RPM_TOP" -bb "$RPM_TOP/SPECS/${PKG_NAME}.spec" >/dev/null 2>&1
    find "$RPM_TOP/RPMS" -name '*.rpm' -exec cp {} "$OUT_DIR/" \;
    echo "    -> $(find "$OUT_DIR" -maxdepth 1 -name "${PKG_NAME}-${VERSION}*.rpm" | head -n 1)"
  else
    echo "==> [AVISO] rpmbuild não encontrado; pulando pacote .rpm."
  fi
fi

# 4. Pacote Arch Linux (PKGBUILD + .pkg.tar.zst)
if want_target "arch"; then
  echo "==> Gerando PKGBUILD para Arch Linux..."
  ARCH_STAGE="$OUT_DIR/arch-${VERSION}"
  mkdir -p "$ARCH_STAGE"
  cp "$UI_BIN" "$CLI_BIN" "$ARCH_STAGE/"
  cp "$ICON_SVG" "$ARCH_STAGE/${PKG_NAME}.svg"
  cp "$ICON_PNG" "$ARCH_STAGE/${PKG_NAME}.png"
  printf '%s' "$DESKTOP_FILE_CONTENT" > "$ARCH_STAGE/${PKG_NAME}.desktop"
  cat > "$ARCH_STAGE/PKGBUILD" <<EOF
pkgname=${PKG_NAME}-bin
pkgver=${VERSION}
pkgrel=1
pkgdesc="Cliente SQL e gerenciador de bancos de dados em Rust (GPUI)"
arch=('${ARCH_PKG}')
license=('GPL-3.0-only')
depends=('glibc' 'gcc-libs' 'fontconfig' 'wayland' 'libxkbcommon')
source=('ferrumdb-ui' 'ferrumdb-cli' '${PKG_NAME}.desktop' '${PKG_NAME}.svg' '${PKG_NAME}.png')
sha256sums=('SKIP' 'SKIP' 'SKIP' 'SKIP' 'SKIP')

package() {
  install -Dm755 "\$srcdir/ferrumdb-ui" "\$pkgdir/usr/bin/ferrumdb-ui"
  install -Dm755 "\$srcdir/ferrumdb-cli" "\$pkgdir/usr/bin/ferrumdb-cli"
  install -Dm644 "\$srcdir/${PKG_NAME}.desktop" "\$pkgdir/usr/share/applications/${PKG_NAME}.desktop"
  install -Dm644 "\$srcdir/${PKG_NAME}.svg" "\$pkgdir/usr/share/icons/hicolor/scalable/apps/${PKG_NAME}.svg"
  install -Dm644 "\$srcdir/${PKG_NAME}.png" "\$pkgdir/usr/share/icons/hicolor/256x256/apps/${PKG_NAME}.png"
}
EOF
  if command -v makepkg >/dev/null 2>&1 && [[ "$(id -u)" -ne 0 ]]; then
    (cd "$ARCH_STAGE" && PKGDEST="$OUT_DIR" makepkg -f --noconfirm >/dev/null 2>&1) || true
  fi
  echo "    -> $ARCH_STAGE/PKGBUILD"
fi

echo ""
echo "Artefatos gerados em $OUT_DIR:"
ls -lh "$OUT_DIR"
