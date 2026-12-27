#!/usr/bin/env bash
# Start Kur with a demo app. Usage: ./run.sh [project-folder]
cd "$(dirname "$0")"
DIR="${1:-$HOME/Kur/demo}"
if [ ! -f "$DIR/app.toml" ]; then ./kur init --template visa-agency --dir "$DIR"; fi
(sleep 1; xdg-open http://localhost:4317 >/dev/null 2>&1) &
exec ./kur serve --dir "$DIR"
