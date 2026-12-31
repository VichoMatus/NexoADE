<picture>
  <source media="(prefers-color-scheme: dark)" srcset="logo/nexoade-blanco.svg">
  <img src="logo/nexoade.svg" width="96" alt="Logo de NexoADE">
</picture>

# NexoADE

App de escritorio donde un equipo de agentes de IA programa contigo. Tú conversas con un Director, y él reparte el trabajo.

https://github.com/user-attachments/assets/9bb69966-264d-47ff-b3bc-094d72269481

El video usa la interfaz real con datos de ejemplo. Parte en silencio: activa el sonido para oír la música.

## Cómo funciona

1. Escribes lo que necesitas y el **Director** responde. Si hay que cambiar código, arma el encargo.
2. El **Senior** lo programa en una copia aparte (un worktree de Git), sin tocar tu carpeta. Si incluyes al **Junior**, hace los cambios chicos con un modelo más económico, y si no los logra al primer intento sigue el Senior.
3. **Seguridad** y **Revisor** revisan el cambio. Si encuentran problemas, lo devuelven para corregir, hasta dos veces.
4. El **Director** te explica qué se hizo, cómo probarlo y si quedó algo pendiente. En modo aprender, lo explica el Tutor.
5. Tú decides si guardarlo en una rama, descartarlo o seguir conversando.

## Qué incluye

- **Varios modelos:** cada agente puede usar Claude, Codex, Antigravity (Gemini, Claude y otros), opencode, GitHub Copilot o un modelo abierto (Ollama, LM Studio o un servidor compatible con la API de OpenAI).
- **Relevo:** si un modelo se queda sin tokens, otro conectado sigue en la misma copia de trabajo.
- **Consultor:** busca en internet lo que el Director necesita saber y trae las fuentes. Recibe solo la pregunta, sin acceso a tu proyecto. Funciona con Claude y Codex. Los demás roles no buscan en internet, salvo los que usan Antigravity, que trae su propio buscador.
- **Revisión de PRs:** pide «revisa el PR 3» y Seguridad y Revisor lo leen a la vez. El Director junta lo que encontraron y te dice si conviene fusionarlo. Tú lo apruebas o pides cambios desde la app.
- **Modo aprender:** un Tutor explica cada trabajo con un resumen, un diagrama, código comentado y una pregunta.
- **Crear desde una idea:** el Director te entrevista y propone un plan antes de programar.
- **Tipos de proyecto:** propio, grupal, de estudio, de trabajo o de código abierto.
- **Mosaicos:** acomoda a tu gusto el chat, los agentes, los archivos y los cambios en vivo. La distribución cambia sola entre ventana horizontal, vertical y chica.
- **PRs de GitHub:** mira los del proyecto con su conversación, cambios y pruebas, tráelos a tu carpeta y crea uno desde un chat. Usa `gh`, el programa oficial de GitHub, con tu propia sesión.
- **Editor:** corrige un archivo sin salir de la app, con colores por lenguaje, números de línea y Ctrl+S. Si alguien más lo cambió mientras tanto, te pregunta antes de reemplazarlo.
- **Visor de archivos:** abre PDF, imágenes, Excel, CSV, Word y PowerPoint dentro de la app, sin instalar nada más.
- **Skills:** detecta las que tienes instaladas para Claude Code, Codex o Antigravity y las del proyecto. Antes de cada pedido, el Director escoge las que sirven. En cada proyecto puedes apagarlas o dejarlas siempre activas, de a una o todas juntas. Funcionan con cualquier modelo.
- **Verificación:** si quieres, cada proyecto tiene un comando de pruebas que corre antes de mostrarte el cambio. Si falla, el trabajo vuelve a quien programa.
- **Fotos de tu app web:** si indicas cómo abrirla, el Probador le saca fotos en tamaño computador y celular después de cada cambio, y lo devuelve si algo se ve mal. Usa un navegador oculto (Chrome, Chromium, Brave o Edge), nunca tu pantalla.
- **Archivos en el chat:** pega, arrastra o adjunta imágenes, PDF, Word, Excel, PowerPoint, texto o código para que el equipo los vea.
- **Dictado:** habla y el texto aparece en el mensaje. Se transcribe en tu computador, sin cuenta ni tokens.
- **Carpetas extra:** el equipo te pide permiso para leer o cambiar algo fuera del proyecto, y tú decides en cada carpeta. Si nombras una ruta que el equipo no puede ver, NexoADE te avisa antes de enviar.
- **Uso de los modelos:** cuánto queda de los límites de Claude, Codex y Antigravity, y cuántos tokens usó cada modelo en NexoADE.
- **Commits y ramas:** ve cómo quedará un commit antes de guardarlo y recorre la historia del proyecto en un árbol.
- **Git y terminal:** cambia de rama y usa la terminal sin salir de la app, con varias pestañas por proyecto.

## Instalar

### En Linux

Funciona en equipos x86_64. Copia esto en una terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/VichoMatus/NexoADE/main/instalar.sh | sh
```

Se instala solo para tu usuario, sin permisos de administrador. Si falta algo en tu sistema, el instalador te dice qué comando usar. Después, NexoADE te avisa cuando hay una versión nueva y se actualiza con un botón.

Necesitas al menos un modelo: `claude`, `codex`, `agy` (Antigravity), `opencode` (1 o 2) o `copilot` con la sesión ya iniciada, u Ollama. Antigravity, opencode, Copilot y la verificación usan además `bwrap`; Antigravity y Copilot, también `xdg-dbus-proxy`.

Para quitarla:

```bash
curl -fsSL https://raw.githubusercontent.com/VichoMatus/NexoADE/main/instalar.sh | sh -s -- --quitar
```

### En Windows (primera versión)

Descarga `nexoade-windows-x86_64.exe` desde [la última versión](https://github.com/VichoMatus/NexoADE/releases/latest), déjalo en una carpeta tuya, como `Documentos\NexoADE`, y ábrelo. Necesitas Windows 10 u 11 de 64 bits y [Git](https://git-scm.com/download/win). Como el programa no tiene una firma pagada, Windows puede avisar que no lo reconoce.

Funciona con `claude`, `codex` y modelos abiertos. Todavía no están Antigravity, opencode, Copilot, la comprobación automática ni las fotos: usan una caja que aísla lo que corre, y en Windows aún no hay una equivalente.

Para quitarla, borra el archivo. Tus chats y ajustes quedan en `%APPDATA%\dev.nexoade.escritorio`.

## Desarrollar

Necesitas Rust estable y los archivos de desarrollo de WebKitGTK 4.1.

```bash
cd app
cargo test
cargo run
```

Para publicar una versión, describe los cambios en `NOVEDADES.md`, haz commit en `main` y ejecuta `./publicar.sh 0.3.0`. GitHub la compila, la prueba y la publica; la app avisa sola a quienes la usan.

## Estructura

- `app/src/sistema.rs`: lo que cambia entre Linux y Windows.
- `ui/`: interfaz en HTML, CSS y JavaScript, sin dependencias. `mosaico.js` acomoda los paneles.
- `ui/commit.js`, `ui/arbol.js` y `app/src/historia.rs`: la vista previa de cada commit y el árbol de ramas.
- `ui/probar.js`: abrir la app del proyecto y revisar cómo se cierra.
- `app/src/general.rs`: el chat general y los comandos que la persona aprueba en él.
- `ui/voz.js` y `app/src/voz.rs`: dictado con [whisper.cpp](https://github.com/ggml-org/whisper.cpp) (licencia MIT, en `app/licencias`), que se descarga solo si la persona lo pide.
- `ui/avisos.js`: sonido y notificación al terminar.
- `ui/escala.js`: tamaño de la app y movimiento de la rueda del mouse.
- `ui/texto.js`: cómo se dibuja una conversación, compartido con el celular.
- `ui/conexion.js`: código QR y permisos de los celulares. `ui/celular.*` es la página que abren y `app/src/celular.rs`, el servidor.
- `ui/github.js`: panel de PRs y creación de uno desde un chat.
- `ui/editor.js`: editor de texto y colores por lenguaje.
- `ui/tipos.js`: íconos por tipo de archivo y de carpeta.
- `ui/visor.js`: lee y dibuja documentos, planillas, presentaciones e imágenes.
- `app/src/nucleo.rs`: flujo del equipo, Git, Tutor, entrevista y relevo.
- `app/src/motor.rs`: Claude Code, Codex y Antigravity, con sus permisos.
- `app/src/otros.rs`: opencode y GitHub Copilot, dentro de la misma caja que Antigravity.
- `app/src/prueba.rs`: corre el comando de verificación en una caja.
- `app/src/fotos.rs`: abre la app web en una caja y la fotografía con un navegador oculto.
- `app/src/uso.rs`: cuenta los tokens y consulta los límites de cada cuenta.
- `app/src/abierto.rs`: modelos abiertos y sus herramientas.
- `app/src/skills.rs`: busca las skills instaladas y prepara su texto para los agentes.
- `app/src/github.rs`: PRs mediante `gh`.
- `app/src/archivos.rs`: explorador de archivos y guardado de lo que editas.
- `ui/terminal.js` y `app/src/consola.rs`: terminal integrada. La dibuja [xterm.js](https://xtermjs.org) (licencia MIT, en `app/licencias`), copiado en `ui/xterm`.
- `app/src/version.rs`: avisos e instalación de versiones nuevas.
- `logo/`: la imagen original (`Nexo.webp`) y el logo en vector: negro, blanco e ícono. Tras cambiar `icono.svg`: `rsvg-convert -w 256 logo/icono.svg -o app/icons/icon.png`.
- `video/`: video de presentación y lo necesario para grabarlo de nuevo con `node video/grabar.mjs`. `guion.js` dice qué ocurre en cada segundo y `musica.py` compone la música.
- `maqueta/`: primera maqueta, con datos simulados.

## Datos y privacidad

Los chats, los ajustes y las claves de servicios externos se guardan en `~/.local/share/dev.nexoade.escritorio`. Las claves quedan sin cifrar, en un archivo que solo tu usuario puede leer. Los agentes envían código al servicio del modelo que elijas, salvo que uses uno local. Los archivos que adjuntas quedan junto a los chats. Los modelos gratuitos de opencode envían tu código a sus proveedores, y algunos lo usan para mejorar el modelo.

Un comando que el equipo escribe en el chat corre solo si tocas «Que lo ejecute el chat», con tus permisos y fuera de la caja. Su resultado queda en el chat y lo leen los modelos del equipo. En el chat general puedes elegir «Ejecutar sin preguntar»: desde ahí corre todo lo que proponga el Director, hasta 20 comandos seguidos, sin mostrártelos antes. Lo que escribes en la terminal de la app no lo ven los agentes.

El dictado graba solo mientras lo pides, transcribe en tu computador y borra la grabación. La primera vez descarga el transcriptor desde GitHub y el modelo desde Hugging Face.

Quien programa con opencode puede usar la terminal, con acceso a internet, pero dentro de una caja: solo escribe en la copia de trabajo, en las cachés de los lenguajes y en los datos de opencode, y no ve el resto de tu carpeta personal. Sí puede leer las claves que guardaste en opencode, porque ese programa las necesita.
