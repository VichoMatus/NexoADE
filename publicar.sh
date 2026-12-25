#!/bin/sh
# Publica una versión:  ./publicar.sh 0.3.0
# Antes, agrega su sección en NOVEDADES.md y haz commit de tus cambios en main.
set -eu
cd "$(dirname "$0")"
v=${1:-}
echo "$v" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || { echo "Uso: ./publicar.sh 0.3.0" >&2; exit 1; }
[ "$(git branch --show-current)" = main ] || { echo "Cámbiate a la rama main." >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "Tienes cambios sin commit." >&2; exit 1; }
grep -qxF "## $v" NOVEDADES.md || { echo "Falta la sección \"## $v\" en NOVEDADES.md." >&2; exit 1; }
git fetch -q --tags origin main
[ -z "$(git tag -l "v$v")" ] || { echo "La versión $v ya existe." >&2; exit 1; }
[ "$(git rev-list --count HEAD..origin/main)" = 0 ] || { echo "Trae primero los cambios de GitHub con git pull." >&2; exit 1; }

sed -i "0,/^version = .*/s//version = \"$v\"/" app/Cargo.toml
sed -i "/^name = \"nexoade\"$/{n;s/.*/version = \"$v\"/}" app/Cargo.lock
if [ -n "$(git status --porcelain)" ]; then git commit -qam "Versión $v"; fi
git tag -a "v$v" -m "NexoADE $v"
git push --atomic origin main "v$v"
echo "GitHub está compilando la versión $v. Cuando termine, la app avisará a quienes la usan."
