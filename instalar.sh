#!/bin/sh
# Instala o actualiza NexoADE para tu usuario, sin permisos de administrador.
#   curl -fsSL https://raw.githubusercontent.com/VichoMatus/NexoADE/main/instalar.sh | sh
# Para quitarla, agrega al final:  -s -- --quitar
set -eu

sitio=${NEXOADE_SITIO:-https://github.com/VichoMatus/NexoADE/releases}
programa=nexoade-linux-x86_64
bin=$HOME/.local/bin
datos=${XDG_DATA_HOME:-$HOME/.local/share}
icono=$datos/icons/hicolor/256x256/apps/nexoade.png
acceso=$datos/applications/nexoade.desktop

fallar() { printf '%s\n' "$1" >&2; exit 1; }

# Todo va dentro de una función para que una descarga cortada no ejecute medio instalador.
principal() {
  if [ "${1:-}" = --quitar ]; then
    rm -f "$bin/nexoade" "$icono" "$acceso"
    echo "NexoADE se quitó. Tus chats y ajustes siguen en $datos/dev.nexoade.escritorio"
    return
  fi

  [ "$(uname -s)" = Linux ] || fallar "Por ahora NexoADE solo funciona en Linux."
  [ "$(uname -m)" = x86_64 ] || fallar "Por ahora NexoADE solo funciona en equipos x86_64."
  for x in curl sha256sum git; do command -v "$x" >/dev/null || fallar "Falta $x. Instálalo y vuelve a intentar."; done

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  # Tras publicar, GitHub puede mezclar por unos minutos dos versiones en "latest". Por eso solo se le pregunta cuál es.
  curl -fsSL --retry 2 -o "$tmp/version.json" "$sitio/latest/download/version.json" || fallar "No se pudo consultar la última versión. Revisa tu conexión e inténtalo de nuevo."
  numero=$(sed -n 's/^ *"version": *"\([0-9][0-9.]*\)".*/\1/p' "$tmp/version.json")
  [ -n "$numero" ] || fallar "GitHub respondió algo que el instalador no entiende. Inténtalo más tarde."
  echo "Descargando NexoADE $numero"
  for f in "$programa" "$programa.sha256" nexoade.png; do
    curl -fsSL --retry 2 -o "$tmp/$f" "$sitio/download/v$numero/$f" || fallar "No se pudo descargar $f. Revisa tu conexión e inténtalo de nuevo."
  done
  (cd "$tmp" && sha256sum -c "$programa.sha256" >/dev/null 2>&1) || fallar "La descarga llegó dañada. Inténtalo de nuevo."
  chmod 755 "$tmp/$programa"

  # Si faltan bibliotecas del sistema, el programa no alcanza a decir su versión.
  if ! version=$("$tmp/$programa" --version 2>"$tmp/error"); then
    if grep -q 'GLIBC' "$tmp/error"; then fallar "Tu sistema es demasiado antiguo para esta versión de NexoADE."; fi
    echo "Falta WebKitGTK, que NexoADE usa para mostrar su ventana. Instálalo con:" >&2
    if command -v pacman >/dev/null; then echo "  sudo pacman -S webkit2gtk-4.1"
    elif command -v apt >/dev/null; then echo "  sudo apt install libwebkit2gtk-4.1-0"
    elif command -v dnf >/dev/null; then echo "  sudo dnf install webkit2gtk4.1"
    elif command -v zypper >/dev/null; then echo "  sudo zypper install libwebkit2gtk-4_1-0"
    else echo "  el paquete WebKitGTK 4.1 de tu distribución"; fi >&2
    fallar "Después vuelve a ejecutar este instalador."
  fi

  mkdir -p "$bin" "$(dirname "$icono")" "$(dirname "$acceso")"
  # Copiar y renombrar permite actualizar aunque la app esté abierta.
  cp "$tmp/$programa" "$bin/.nexoade-nueva"
  mv -f "$bin/.nexoade-nueva" "$bin/nexoade"
  cp "$tmp/nexoade.png" "$icono"
  cat > "$acceso" <<FIN
[Desktop Entry]
Type=Application
Name=NexoADE
Comment=Equipo de agentes para programar
Exec="$bin/nexoade"
Icon=nexoade
Terminal=false
Categories=Development;
StartupWMClass=nexoade
FIN
  if command -v update-desktop-database >/dev/null; then update-desktop-database "$(dirname "$acceso")" 2>/dev/null || true; fi
  echo "Listo: $version quedó instalada. Búscala en tu menú de aplicaciones."
}

principal "$@"
