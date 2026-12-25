# NexoADE

App de escritorio donde un equipo de agentes de IA programa contigo. Tú conversas con un Director, y él reparte el trabajo.

![Captura de NexoADE en modo aprender](captura.png)

## Cómo funciona

1. Escribes lo que necesitas y el **Director** responde. Si hay que cambiar código, arma el encargo.
2. El **Senior** lo programa en una copia aparte (un worktree de Git), sin tocar tu carpeta.
3. **Seguridad** y **Revisor** revisan el cambio. Si encuentran problemas, lo devuelven para corregir, hasta dos veces.
4. Tú decides si guardarlo en una rama, descartarlo o seguir conversando.

## Qué incluye

- **Varios modelos:** cada agente puede usar Claude, Codex, Gemini o un modelo abierto (Ollama, LM Studio o un servidor compatible con la API de OpenAI).
- **Relevo:** si un modelo se queda sin tokens, otro conectado sigue en la misma copia de trabajo.
- **Modo aprender:** un Tutor explica cada trabajo con un resumen, un diagrama, código comentado y una pregunta.
- **Crear desde una idea:** el Director te entrevista y propone un plan antes de programar.
- **Tipos de proyecto:** propio, grupal, de estudio, de trabajo o de código abierto.
- **Panel lateral:** actividad de cada agente, archivos y cambios en vivo. También puedes cambiar de rama y abrir una terminal.

## Requisitos

Por ahora solo funciona en Linux.

- Git, curl y WebKitGTK 4.1.
- Rust estable, para compilar.
- Al menos un modelo, con la sesión ya iniciada: `claude`, `codex`, `agy` (Gemini) u Ollama. Gemini necesita además `bwrap` y `xdg-dbus-proxy`.

## Compilar

```bash
cd app
cargo test
cargo build --release
install -Dm755 target/release/nexoade ~/.local/bin/nexoade
```

## Estructura

- `ui/`: interfaz en HTML, CSS y JavaScript, sin dependencias.
- `app/src/nucleo.rs`: flujo del equipo, Git, Tutor, entrevista y relevo.
- `app/src/motor.rs`: Claude Code, Codex y Gemini, con sus permisos.
- `app/src/abierto.rs`: modelos abiertos y sus herramientas.
- `app/src/archivos.rs`: explorador de archivos y terminal.
- `maqueta/`: primera maqueta, con datos simulados.

## Datos y privacidad

Los chats, los ajustes y las claves de servicios externos se guardan en `~/.local/share/dev.nexoade.escritorio`. Las claves quedan sin cifrar, en un archivo que solo tu usuario puede leer. Los agentes envían código al servicio del modelo que elijas, salvo que uses uno local.
