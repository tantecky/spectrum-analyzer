#!/usr/bin/env bash
# Builds the production PWA into dist/ and generates its service worker.
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi

trunk build --release "$@"
python3 scripts/generate_sw.py dist

echo
echo "Production build ready in dist/."
echo "Serve it over HTTPS (or localhost) so the service worker and microphone work:"
echo "  python3 -m http.server 8080 --directory dist"
