#!/bin/sh
# Completa una carpeta que ya tiene el programa con lo que leen el instalador y la app:  ./empaquetar.sh 0.3.0 carpeta
set -eu
v=$1 d=$2
awk -v t="## $v" '$0==t{s=1;next} /^## /{s=0} s' "$(dirname "$0")/NOVEDADES.md" > "$d/notas.md"
[ -s "$d/notas.md" ] || { echo "Falta la sección \"## $v\" en NOVEDADES.md." >&2; exit 1; }
cd "$d"
sha256sum nexoade-linux-x86_64 > nexoade-linux-x86_64.sha256
jq -n --arg v "$v" --rawfile n notas.md --arg s "$(cut -d' ' -f1 nexoade-linux-x86_64.sha256)" '{version:$v,notas:$n,sha256:$s}' > version.json
