#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

SKIP_CHECKS=0
STRIP_BIN=1

for arg in "$@"; do
  case "$arg" in
    --skip-checks) SKIP_CHECKS=1 ;;
    --no-strip) STRIP_BIN=0 ;;
    -h|--help)
      cat <<'EOF'
Uso: ./scripts/build-release.sh [opções]

Opções:
  --skip-checks   Pula clippy e testes antes do build release
  --no-strip      Não executa strip nos binários gerados
  -h, --help      Exibe esta ajuda
EOF
      exit 0
      ;;
    *)
      echo "Opção desconhecida: $arg" >&2
      exit 1
      ;;
  esac
done

if [[ "$SKIP_CHECKS" -eq 0 ]]; then
  echo "==> Executando clippy..."
  cargo clippy --offline --workspace --no-deps -- -D warnings

  echo "==> Executando testes..."
  cargo test --offline --workspace
fi

echo "==> Compilando build de produção (release)..."
cargo build --release --offline --workspace

UI_BIN="$ROOT_DIR/target/release/ferrumdb-ui"
CLI_BIN="$ROOT_DIR/target/release/ferrumdb-cli"

if [[ "$STRIP_BIN" -eq 1 ]] && command -v strip >/dev/null 2>&1; then
  echo "==> Removendo símbolos de debug (strip)..."
  strip "$UI_BIN" "$CLI_BIN"
fi

echo ""
echo "Build de produção concluído:"
ls -lh "$UI_BIN" "$CLI_BIN"
