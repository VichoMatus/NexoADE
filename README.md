<picture>
  <source media="(prefers-color-scheme: dark)" srcset="logo/nexoade-blanco.svg">
  <img src="logo/nexoade.svg" width="96" alt="Logo de NexoADE">
</picture>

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
- **Mosaicos:** acomoda a tu gusto el chat, los agentes, los archivos y los cambios en vivo. La distribución cambia sola entre ventana horizontal, vertical y chica.
- **Visor de archivos:** abre PDF, imágenes, Excel, CSV, Word y PowerPoint dentro de la app, sin instalar nada más.
- **Skills:** detecta las que tienes instaladas para Claude Code, Codex o Gemini y las del proyecto. Eliges cuáles se usan en cada proyecto y, antes de cada pedido, el Director escoge las que sirven. Funcionan con cualquier modelo.
- **Git y terminal:** cambia de rama o abre una terminal en la carpeta del proyecto.

## Instalar

Funciona en Linux x86_64. Copia esto en una terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/VichoMatus/NexoADE/main/instalar.sh | sh
```

Se instala solo para tu usuario, sin permisos de administrador. Si falta algo en tu sistema, el instalador te dice qué comando usar. Después, NexoADE te avisa cuando hay una versión nueva y se actualiza con un botón.

Necesitas al menos un modelo: `claude`, `codex` o `agy` (Gemini) con la sesión ya iniciada, u Ollama. Gemini usa además `bwrap` y `xdg-dbus-proxy`.

Para quitarla:

```bash
curl -fsSL https://raw.githubusercontent.com/VichoMatus/NexoADE/main/instalar.sh | sh -s -- --quitar
```

## Desarrollar

Necesitas Rust estable y los archivos de desarrollo de WebKitGTK 4.1.

```bash
cd app
cargo test
cargo run
```

Para publicar una versión, describe los cambios en `NOVEDADES.md`, haz commit en `main` y ejecuta `./publicar.sh 0.3.0`. GitHub la compila, la prueba y la publica; la app avisa sola a quienes la usan.

## Estructura

- `ui/`: interfaz en HTML, CSS y JavaScript, sin dependencias. `mosaico.js` acomoda los paneles.
- `ui/visor.js`: lee y dibuja documentos, planillas, presentaciones e imágenes.
- `app/src/nucleo.rs`: flujo del equipo, Git, Tutor, entrevista y relevo.
- `app/src/motor.rs`: Claude Code, Codex y Gemini, con sus permisos.
- `app/src/abierto.rs`: modelos abiertos y sus herramientas.
- `app/src/skills.rs`: busca las skills instaladas y prepara su texto para los agentes.
- `app/src/archivos.rs`: explorador de archivos y terminal.
- `app/src/version.rs`: avisos e instalación de versiones nuevas.
- `logo/`: la imagen original (`Nexo.webp`) y el logo en vector: negro, blanco e ícono. Tras cambiar `icono.svg`: `rsvg-convert -w 256 logo/icono.svg -o app/icons/icon.png`.
- `maqueta/`: primera maqueta, con datos simulados.

## Datos y privacidad

Los chats, los ajustes y las claves de servicios externos se guardan en `~/.local/share/dev.nexoade.escritorio`. Las claves quedan sin cifrar, en un archivo que solo tu usuario puede leer. Los agentes envían código al servicio del modelo que elijas, salvo que uses uno local.
