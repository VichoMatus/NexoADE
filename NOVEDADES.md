# Novedades

Lo que cambia en cada versión, escrito para quien usa la app. NexoADE muestra la sección correspondiente al actualizarse.

## 0.20.1

- **El equipo te pide el acceso que le falta:** si necesita leer o cambiar algo fuera del proyecto, aparece un botón para permitirlo y sigue desde ahí. También aparece cuando un agente choca con el límite y no lo pide.
- **Puede escribir en otras carpetas, si tú quieres:** antes solo podía leerlas. Te muestra qué archivos cambió ahí y el equipo también los revisa. Ojo: en esas carpetas no hay copia, así que «Descartar» no deshace esos cambios.
- **Configuración de tus programas:** puede pedirte una carpeta de `.config`, como la de tu escritorio. Las que suelen guardar claves o sesiones siguen bloqueadas.
- En las opciones del proyecto, «Carpetas» muestra cuáles puede solo leer y cuáles puede cambiar.

## 0.20.0

- **Cada chat se llama según su tema:** el Director le pone nombre en su primera respuesta, sin gastar otra consulta. Puedes cambiarlo con el lápiz, con doble clic o con F2. La lista ahora separa los chats por día. Los chats antiguos reciben su nombre con el próximo mensaje.
- **Mira el commit antes de guardarlo:** «Guardar en rama» muestra el título, la descripción, cada archivo con sus cambios y el lugar que ocupará en la rama. Se guarda solo lo que viste: si algo cambió mientras tanto, te lo vuelve a mostrar. «Sin commit», bajo el mensaje, hace lo mismo con los cambios de tu carpeta.
- **Árbol de commits y ramas:** un panel nuevo dibuja la historia del proyecto, con todas sus ramas, lo que falta guardar y el chat de cada rama. Toca un commit para ver qué cambió o para cambiarte a su rama.
- **NexoADE para Windows, primera versión:** un `.exe` que se abre sin instalar y se actualiza con el mismo botón. Funciona con Claude, Codex y modelos abiertos, con la terminal, el dictado, «Probar», GitHub y el chat general. Todavía no están Antigravity, opencode, Copilot, la comprobación automática ni las fotos.
- **Menos programas necesarios en Linux:** ya no hace falta `sha256sum` para actualizar ni para instalar el dictado.

## 0.19.2

- **Siempre ves qué está abierto:** si abriste tu app o un servidor desde un chat, encima del mensaje aparece su dirección o su comando, con un botón «Cerrar». Antes se perdía al seguir conversando.
- **«Probar» siempre a mano:** en un proyecto está debajo del mensaje, junto a «Terminal». Si no hay cambios del equipo, abre la app desde tu carpeta.
- **El Director sabe qué botones ves** y qué tienes abierto, para no mandarte a buscar algo que no está.

## 0.19.1

- **El equipo dice quién trabaja en cada proyecto:** si un rol está en el equipo pero no participa en lo que tienes abierto, la lista lo marca, explica por qué y te lleva con un botón a configurarlo. Por ejemplo, el Probador necesita saber cómo se abre tu app web.

## 0.19.0

- **Habla en vez de escribir:** toca el micrófono junto al mensaje, o usa Ctrl+M, y di lo que necesitas. El texto aparece en el cuadro para que lo revises antes de enviarlo.
- **Tu voz no sale de tu computador:** se transcribe ahí mismo, sin cuenta ni tokens, y la grabación se borra al terminar. La primera vez NexoADE te pide permiso para descargar unos 195 MB.
- **Idioma a elección** en Ajustes, en «Voz», donde también puedes quitarlo.
- **Terminal dentro de NexoADE:** es un panel más, que puedes mover y agrandar. Cada proyecto tiene las suyas, con varias pestañas, y siguen abiertas aunque cambies de chat. Con «Lo ejecuto yo», el comando queda escrito ahí para que lo revises y presiones Enter.
- **Permisos en el chat general:** junto al mensaje eliges «Preguntar antes», como hasta ahora, o «Ejecutar sin preguntar», para que encadene los comandos hasta terminar. Corre con tus permisos y lo puedes detener cuando quieras. Desde el celular siempre pregunta.
- **Adjunta cualquier archivo:** Word, Excel, PowerPoint, PDF, CSV, código o texto, hasta 25 MB cada uno. NexoADE les saca el texto para que los lea cualquier modelo.

## 0.18.0

- **Chat general:** la primera pestaña, con el logo de NexoADE, es un asistente para lo que quieras: resolver dudas, escribir, estudiar, planificar o arreglar algo de tu computador. No necesita un proyecto.
- **Tú eliges quién ejecuta los comandos:** cuando el chat te da uno, en el chat general o en un proyecto, puedes tocar «Que lo ejecute el chat» y el resultado queda en la conversación, o «Lo ejecuto yo» y se abre la terminal con el comando copiado. Nada corre sin que lo pidas.
- **«Probar» ya sabe cómo se abre tu app:** toma el comando que el equipo dejó en el chat o, si no hay, el que corresponde a los archivos del proyecto. La primera vez lo ves y confirmas; después se abre directo. Si es una app web, el navegador se abre solo cuando está lista.
- **Proyectos sin Git:** en vez de un error, NexoADE te ofrece prepararlo con un botón y el equipo sigue con lo que pediste. Las claves y las dependencias quedan fuera.

## 0.17.0

- **Los revisores saben qué se acordó:** reciben lo que encargó el Director y tus mensajes anteriores, no solo el último. Así no devuelven algo que tú pediste.
- **Las objeciones necesitan respaldo:** quien revisa no puede bloquear por algo que solo recuerda. Puede leer el código de las dependencias de Rust, ve qué comandos se ejecutaron y conoce la respuesta de quien programó.
- **Un modelo ya no revisa su propio trabajo:** si a alguien se le acaban los tokens, su relevo es distinto de quien está al otro lado de la revisión. Si no queda otro, NexoADE te avisa.
- **Advertencias nuevas del compilador:** si aparecen en líneas que cambió el equipo, vuelven a corregirse aunque las pruebas pasen.
- **El Director ve lo que pasó de verdad:** los comandos ejecutados con su resultado, quién puede ejecutarlos, y el registro de tu app mientras sigue abierta con «Probar».
- **«Probar» muestra el comando** con el que se abrió la app.

## 0.16.2

- **«Probar» abre el programa correcto:** si un programa del proyecto es el que muestra la interfaz de quickshell, NexoADE sugiere ese. Antes la interfaz podía quedar cargada sin aparecer.
- **«No apareció en pantalla»:** un botón nuevo después de probar la app, para que el equipo busque la causa. También puedes cambiar el comando ahí mismo.
- **El Director no da por comprobado lo que nadie vio:** que la app abra sin errores ya no cuenta como prueba.

## 0.16.1

- **El Director ya no se detiene por una respuesta mal escrita:** con algunos modelos, el chat terminaba en «no entregó una respuesta válida» y no podía continuar.
- **Las respuestas dejan de aparecer como código**, repetidas y con textos como «encargo» o «quien».

## 0.16.0

- **NexoADE te avisa cuando el equipo termina**, con un sonido propio. Suena distinto si algo espera por ti, como una pregunta, un permiso o un error.
- **Notificación si estás en otra ventana:** tócala y vuelves directo a ese chat. Puedes probar o apagar los dos avisos en Ajustes, en «Avisos».
- **Prueba la app sin salir de NexoADE:** el botón «Probar» la abre con los cambios del equipo, antes de guardarlos. Al cerrarla, el chat muestra sus errores y los procesos que quedaron abiertos, y puedes pedir que el equipo lo corrija con un clic.
- **Los agentes saben dónde están:** conocen NexoADE, a sus compañeros y lo que la app hace sola, así que ya no culpan al entorno ni te mandan a la terminal.

## 0.15.0

- **NexoADE compila y prueba por ti:** cuando el equipo termina, te ofrece correr las pruebas del proyecto, como `cargo test`, y dejarlas activas para cada cambio. Si fallan, el equipo recibe el error y lo corrige. Puedes cambiar el comando ahí mismo o en las opciones del proyecto, en «Revisión y fotos».
- **Funciona aunque Rust, Node o Go estén recién instalados:** antes, la comprobación fallaba si nunca habías descargado una dependencia.
- **El Director conoce mejor a NexoADE:** ya no te manda a la terminal por algo que la app hace sola.

## 0.14.2

- **Lee tranquilo mientras el equipo trabaja:** si subes, aunque sea un poco, el chat y el panel de Agentes se quedan donde estás. «Ir a lo último» te devuelve al final cuando quieras.
- **Los mensajes largos se muestran desde el principio**, y lo que tenías abierto o seleccionado ya no se cierra con cada avance. También en el celular.

## 0.14.1

- **Tus cambios sin commit ya no detienen al equipo:** si tienes archivos sin guardar en Git, NexoADE te los muestra en el chat. Con «Guardar en un commit y seguir» el equipo parte desde ellos, sin que abras la terminal.
- **El equipo recibe tus commits nuevos:** antes, un chat ya empezado seguía viendo la versión anterior del proyecto. Ahora su copia se pone al día en cada mensaje y conserva lo que el equipo llevaba hecho.

## 0.14.0

- **Cambia el tamaño de la app:** achícala para ver más texto o agrándala para leer mejor, con Ctrl y +, Ctrl y −, o Ctrl y la rueda del mouse. También está en Ajustes, en «Apariencia».
- **Formato al escribir:** empieza una línea con «1.» o «-» y la lista se ordena sola. Mayús y Enter agrega el punto siguiente, Tab lo deja dentro del anterior, y Ctrl+B o Ctrl+I ponen en negrita o cursiva lo seleccionado. Tus mensajes se muestran con ese formato.
- **La rueda libre del mouse responde al instante:** antes, al girarla muy rápido, la página casi no avanzaba hasta que se detenía.
- **Mejor lectura en pantallas verticales:** las tablas, el código y los nombres de archivo largos se acomodan al ancho del chat.

## 0.13.0

- **NexoADE en tu celular:** toca el ícono del celular, escanea el código QR y sigue a tu equipo desde la misma red wifi. Puedes leer los chats, ver qué hace cada agente, escribirles y detenerlos. Parte desactivado y cada celular se autoriza en el computador.
- **Permiso para otras carpetas:** si al equipo le falta algo que está fuera del proyecto, te pide permiso en el chat. Con «Permitir y seguir» puede leer esa carpeta, sin cambiarla, y continúa.
- **Nueva animación al abrir:** el logo se dibuja en un segundo y da paso a la app.
- **Arreglos:** las planillas de Excel y CSV vuelven a abrirse en el visor, y las respuestas a una entrevista se envían bien.

## 0.12.1

- **Arma tu lista de relevos:** en «Sin tokens» ahora puedes poner los modelos que quieras, en el orden que quieras y varios del mismo programa. Por ejemplo, Claude y Gemini dentro de Antigravity, o los gratis primero.
- **Cada modelo gratis de opencode va por separado:** si uno agota su cupo, los demás siguen disponibles.

## 0.12.0

- **Junior, un segundo programador:** ponle un modelo económico y el Director le encargará los cambios chicos. Lo grande o delicado sigue yendo al Senior. También puedes pedir en tu mensaje que lo haga uno u otro.
- **Si el Junior no puede, sigue el Senior:** pasa solo, tras un único intento, si falla la verificación, si Seguridad, Revisor u otro control devuelve el trabajo, o si el Junior no logra terminar. El Senior parte de lo avanzado, y el chat te cuenta por qué cambió de manos.
- **Cómo activarlo:** viene fuera del equipo. Ábrelo en «Editar equipo», elige su modelo y toca «Incluir en el equipo».

## 0.11.1

- **opencode 2:** NexoADE ya funciona con la versión 2, además de la 1, con sus modelos y niveles de esfuerzo. Sus ejecuciones quedan archivadas para no llenar tu historial de opencode.
- **opencode en Ubuntu y Debian:** en esos sistemas no lograba abrirse. Corregido.
- **Mensajes más claros:** si opencode falla por algo que no es la sesión, ya no te pide iniciarla de nuevo. Si el modelo no responde, verás que está reintentando.

## 0.11.0

- **El equipo ve tu app web:** el nuevo agente Probador la abre después de cada cambio, le saca fotos como se ve en computador y en celular, y devuelve el trabajo si algo quedó mal puesto, cortado o distinto de lo que pediste. Las fotos quedan en el chat.
- **Cómo activarlo:** en las opciones del proyecto, escribe el comando que abre la app y su dirección. Por ahora mira solo esa página, sin hacer clics.
- **Tu pantalla no se fotografía:** usa un navegador oculto con un perfil vacío, sin tus sesiones. Las fotos se envían al modelo que elijas para el Probador.
- **Chat más limpio:** de cada revisión se ve el resumen, y sus observaciones se abren con un clic. Las rutas largas se muestran solo con el nombre del archivo y su ícono; la ruta completa aparece al pasar el mouse.
- **Sal con Esc:** los ajustes y las demás pantallas se cierran con la tecla Esc o con el botón ✕. Si tienes cambios sin guardar, la app te pregunta antes.
- **Ajustes por apartados:** los de la app y los de cada proyecto ahora están separados por tema.

## 0.10.1

- **El Director te explica el resultado:** en modo Automático, cuando el equipo termina, el Director cuenta qué se hizo, qué cambió, cómo probarlo y si quedó algo pendiente. Antes lo último del chat eran las revisiones.
- **Copiar:** cada mensaje y cada bloque de código del chat tiene un botón para copiar su texto.

## 0.10.0

- **Aprueba PRs o pide cambios sin salir de NexoADE:** hazlo desde el panel «PRs» o bajo la respuesta del Director cuando el equipo revisa uno. Si el equipo encontró problemas, el mensaje ya viene escrito para que lo edites. Nada se envía hasta que tú lo confirmas.
- **El equipo revisa los PRs:** si pides «revisa el PR 3», Seguridad y Revisor lo leen a la vez y dejan su opinión en el chat. Después, el Director te dice si conviene fusionarlo. Antes lo hacía él solo.

## 0.9.0

- **Agente Consultor:** busca en internet cuando el Director necesita un dato actual, o cuando le pides averiguar algo. Trae un resumen con sus fuentes. Usa modelos de Claude o Codex, y puedes sacarlo en «Equipo».
- **Tu código no sale con él:** el Consultor recibe solo la pregunta del Director. No ve tu proyecto, tus archivos ni tus notas.
- **Codex más cerrado:** los demás agentes que usan Codex ven tu proyecto, así que ya no buscan en internet por su cuenta. Eso lo hace el Consultor.
- **Enlaces:** los que aparecen en el chat ahora se abren en tu navegador.

## 0.8.1

- **Pregunta por los PRs en el chat:** el Director ahora ve los de tu proyecto. Pídele la lista, o nombra uno por su número para que lea su conversación y sus cambios.
- **Tablas:** las que escriben los agentes ahora se ven como tablas.

## 0.8.0

- **Conecta GitHub:** el panel nuevo «PRs» muestra los PRs del proyecto, abiertos y cerrados, con su conversación, sus cambios y sus pruebas.
- **Crea un PR desde un chat:** cuando guardas los cambios en su rama, un botón la sube a GitHub y abre el PR. Antes puedes revisar el título, la descripción y la rama de destino.
- **Trae un PR a tu carpeta:** cambia a su rama con un clic para probarlo.
- **Tu clave queda en GitHub:** NexoADE usa `gh`, su programa oficial. Si aún no iniciaste sesión, puedes hacerlo desde la app con un código.

## 0.7.0

- **Edita archivos en la app:** abre uno en Archivos y escribe. Tiene colores por lenguaje, números de línea, sangría automática, deshacer y Ctrl+S para guardar.
- **No pierdes cambios:** lo que no guardas se conserva al cambiar de archivo o de chat, y la app te pregunta antes de cerrarse. Si el archivo cambió por otro lado, eliges qué versión queda.
- **Sin chocar con el equipo:** mientras los agentes trabajan en su copia, esos archivos solo se pueden leer.
- **Íconos nuevos:** cada tipo de archivo y de carpeta tiene el suyo, con color.

## 0.6.1

- **Tus skills se usan solas:** las que tienes instaladas ahora parten en «Cuando sirva», y el Director elige las que ayudan en cada pedido. Antes la mayoría partía apagada. Se respeta lo que ya hayas elegido.
- **Todas de una vez:** botones para activar o apagar todas las skills, o solo las que encuentres al buscar.
- **Corregido:** abrir las skills apenas inicia la app ya no te lleva a Ajustes.

## 0.6.0

- **Más modelos:** Antigravity ahora muestra todos los suyos, también los de Claude. Además puedes conectar opencode, con modelos gratuitos, y GitHub Copilot.
- **Verificación:** define un comando de pruebas en el formato del proyecto. Corre antes de mostrarte el cambio y, si falla, el trabajo vuelve a quien programa.
- **Imágenes en el chat:** pega, arrastra o adjunta capturas y el equipo las verá.
- **Otras carpetas:** el equipo puede leer carpetas fuera del proyecto si les das acceso. Si nombras una ruta que no puede ver, NexoADE te avisa antes de enviar.
- **Uso de los modelos:** una pantalla nueva muestra cuánto queda de tus límites y cuántos tokens usó cada modelo.
- **Se lee mejor:** títulos, listas y enlaces se ven con formato, el panel de agentes resume en una línea y los mensajes largos se pliegan.
- **Mejor trabajo en equipo:** el Senior reutiliza lo que ya existe, no toca archivos ajenos ni cambia tus pruebas para que pasen, y dice qué quedó pendiente.
- **Skills:** también encuentra las de `~/.gemini/config/skills`.

## 0.5.0

- **Visor de archivos:** en la pestaña Archivos ahora puedes ver PDF, imágenes, Excel, CSV, Word y PowerPoint sin salir de NexoADE.
- **Ampliar:** cada archivo puede ocupar toda la ventana, y volver al panel con Esc.
- **Abrir con otro programa:** un botón abre el documento con la aplicación que usas normalmente.

## 0.4.0

- **Skills:** NexoADE encuentra las que ya tienes instaladas y las de cada proyecto. Bajo el chat puedes ver cuáles están activas y dejarlas en Siempre, Cuando sirva o Apagada.
- **El Director elige primero:** en cada pedido revisa las skills activas y escoge las que sirven. Las verás bajo tu mensaje. También puedes pedir una escribiendo `/nombre`.
- **Recomendadas:** ponytail queda siempre activa si la tienes. Las demás recomendadas se usan cuando sirven.

## 0.3.0

- **Paneles a tu gusto:** mueve, junta, agranda u oculta el chat, el historial, los agentes, los archivos y los cambios. Está en el botón de distribución, arriba a la derecha.
- **Se adapta a tu pantalla:** hay una distribución para ventana horizontal, otra para vertical y otra para ventanas chicas. Cambia sola y recuerda cada una.
- **Ventanas más chicas:** ahora puedes achicar NexoADE hasta el tamaño de una columna.

## 0.2.1

- **Logo nuevo:** cuatro piezas unidas en un solo nudo, como los agentes que trabajan juntos.

## 0.2.0

- **Instalación con un solo comando**, sin compilar nada.
- **Avisos de versión nueva:** aparece un botón arriba a la derecha y la app se actualiza sola cuando tú lo decides.
- **Novedades:** después de actualizar verás un resumen como este.

## 0.1.0

- Primera versión.
