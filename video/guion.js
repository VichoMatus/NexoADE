// Guion del video: qué hace el equipo, qué muestra la cámara y qué dice el rótulo en cada segundo.
const $=id=>document.getElementById(id),app=$('app'),PROBLEMA=8.8,DURA=PROBLEMA+66.2;
const C={ambar:'#eab54f',azul:'#6fa8f5',coral:'#f27d72',verde:'#5fca90',lila:'#b993f5',blanco:'#f2f2f2'};

/* Núcleo simulado */
const P='/home/ana/proyectos/tienda',COPIA='/home/ana/.nexoade/worktrees/1',PEDIDO='Agrega cupones de descuento al carrito';
const rol=(id,nombre,color,tipo,modelo='claude-sonnet-5-6')=>({id,nombre,color,tipo,modelo,motor:'claude',esfuerzo:'medium',activo:true,instrucciones:''});
const roles=[rol('director','Director','ambar','director'),rol('senior','Senior','azul','editor','claude-opus-5-6'),rol('seguridad','Seguridad','coral','control'),rol('revisor','Revisor','verde','control'),rol('tutor','Tutor','lila','tutor')];
const NUEVO=(ruta,ls)=>`diff --git a/${ruta} b/${ruta}\nnew file mode 100644\n--- /dev/null\n+++ b/${ruta}\n@@ -0,0 +1,${ls.length} @@\n${ls.map(l=>'+'+l).join('\n')}\n`;
const CUPONES=arg=>['const CUPONES = {','  VERANO10: 10,','  BIENVENIDA: 15,','};','',`export function descuento(${arg}) {`,'  const clave = codigo.trim().toUpperCase();','  return CUPONES[clave] ?? 0;','}'];
const CARRITO=`diff --git a/src/carrito.js b/src/carrito.js\n--- a/src/carrito.js\n+++ b/src/carrito.js\n@@ -1,6 +1,8 @@\n+import { descuento } from './cupones.js';\n+\n-export function total(carrito) {\n+export function total(carrito, cupon) {\n   const suma = carrito.reduce(\n     (a, p) => a + p.precio * p.cantidad, 0);\n-  return suma;\n+  const rebaja = descuento(cupon) / 100;\n+  return Math.round(suma * (1 - rebaja));\n }\n`;
const LECCION={titulo:'Valores por defecto en una función',
  resumen:'El carrito ahora acepta un cupón. `total` suma los precios y le pide a `descuento` el porcentaje que corresponde. Si no hay cupón, el porcentaje es 0 y el total no cambia.',
  diagrama:{nodos:[{id:'a',texto:'Productos del carrito',cambio:false},{id:'b',texto:'Suma los precios',cambio:false},{id:'c',texto:'Busca el cupón',cambio:true},{id:'d',texto:'Resta el porcentaje',cambio:true},{id:'e',texto:'Total a pagar',cambio:false}],
    flechas:[{de:'a',a:'b',texto:'precio y cantidad'},{de:'b',a:'c',texto:'guarda en suma'},{de:'c',a:'d',texto:'10, 15 o 0'},{de:'d',a:'e',texto:'redondea'}]},
  pasos:[],
  codigo:[{archivo:'src/cupones.js',codigo:"export function descuento(codigo = '') {\n  const clave = codigo.trim().toUpperCase();\n  return CUPONES[clave] ?? 0;\n}",explicacion:"Con `codigo = ''`, la función también sirve cuando nadie escribe un cupón."}],
  conceptos:[],
  pregunta:{enunciado:'¿Qué devuelve `descuento()` si la llamas sin cupón?',opciones:['`0`','`undefined`','Un error'],correcta:0,explicacion:'Usa el texto vacío, no encuentra ese cupón y devuelve 0.'}};

let W,T=0,M=null,diff='';
const emitir=()=>W.avisar('mision',structuredClone(M));
const cambia=f=>()=>{M.t=T;f();emitir()};
const empieza=(r,texto)=>M.notas.push({rol:r,inicio:T,fin:null,texto});
const termina=r=>M.notas.findLast(n=>n.rol===r).fin=T;
const hace=(r,texto)=>M.acciones.push({t:T,rol:r,texto});
const dice=(r,texto,mas={})=>M.mensajes.push({t:T,rol:r,texto,alerta:false,leccion:null,entrevista:null,skills:[],imagenes:[],acceso:[],prs:[],sin_commit:0,...mas});
const MODELOS={claude:['Claude',[['claude-sonnet-5-6','Sonnet 5.6'],['claude-opus-5-6','Opus 5.6']]],codex:['Codex',[['gpt-6-luna','GPT-6-Luna']]],gemini:['Antigravity',[['gemini-4-neon','Gemini Neon']]],abiertos:['Ollama',[['qwen3','qwen3']]]};
const PR={numero:12,titulo:'Avisar cuando se envía un pedido',autor:'camila',estado:'OPEN',borrador:false,rama:'aviso-envio',base:'main',actualizado:'2026-01-15T09:30:00Z',revision:'',mas:3,menos:0,pruebas:[{nombre:'pruebas',estado:'bien'}]};
const PR_DIFF="diff --git a/src/pedidos.js b/src/pedidos.js\n--- a/src/pedidos.js\n+++ b/src/pedidos.js\n@@ -8,3 +8,6 @@\n export async function enviar(pedido) {\n   await guardar(pedido, 'enviado');\n+  await correo(pedido.cliente, {\n+    asunto: 'Tu pedido va en camino',\n+  });\n }\n";
const FUENTE="import { descuento } from './cupones.js';\n\n// Total a pagar, con el cupón ya aplicado.\nexport function total(carrito, cupon) {\n  const suma = carrito.reduce(\n    (a, p) => a + p.precio * p.cantidad, 0);\n  const rebaja = descuento(cupon) / 100;\n  return Math.round(suma * (1 - rebaja));\n}\n";
const VENTAS='Producto,Unidades,Precio,Total\nTaza,42,5990,251580\nCuaderno,31,3490,108190\nMochila,12,24990,299880\nBotella,27,8990,242730\nLámpara,9,18990,170910\nLápices,64,1990,127360\n';
const ARBOL={'':['src/','pruebas/','package.json','README.md','ventas.csv'],src:['carrito.js','productos.js'],pruebas:['carrito.test.js']};
const ordenes={
  ajustes:()=>({configurado:true,sin_avisos:true,proveedores:['claude','codex','gemini','abiertos'],relevos:[],proyectos:{[P]:{formato:'propio',aprender:true,nivel:'inicial',notas:'',skills:{},carpetas:[],verificar:'',abrir:'',direccion:''}}}),
  roles:()=>structuredClone(roles),novedades:()=>({version:'0.15.0',notas:''}),listar:()=>[],skills_de:()=>[],fuera:()=>[],comando_sugerido:()=>null,
  repo:()=>({actual:'main',ramas:[],sin_commit:0,delante:0,detras:0,github:true}),
  catalogo:({parte})=>MODELOS[parte]?[{id:parte,nombre:MODELOS[parte][0],url:null,propio:false,falta:null,instalado:true,entrar:null,modelos:MODELOS[parte][1].map(([id,nombre])=>({id,nombre,esfuerzos:['low','medium','high'],normal:'medium'}))}]:[],
  prs:()=>({repo:'ana/tienda',publico:false,base:'main',prs:[PR]}),ver_pr:()=>({pr:PR,cabeza:'a1b2c3',mio:false,cuerpo:'Avisa por correo cuando el pedido sale de la bodega.',choca:false,ajeno:false,recortado:false,diff:PR_DIFF,comentarios:[{autor:'benja',fecha:'2026-01-15T09:20:00Z',texto:'¿Qué pasa si el correo no se puede enviar?',tipo:'comento',lugar:null}]}),
  huella:()=>'1',leer_bytes:()=>new W.TextEncoder().encode(VENTAS).buffer,abrir_texto:()=>({texto:FUENTE,huella:'1',utf8:true,fijo:null}),
  carpeta:({ruta})=>[...(ARBOL[ruta]||[]),...(ruta==='src'&&diff.includes('b/src/cupones.js')?['cupones.js']:[])].map(n=>({nombre:n.replace('/',''),carpeta:n.endsWith('/')})),
  cambios:()=>diff,
  enviar:({texto})=>{M={id:'1',objetivo:texto,repo:P,rama:'',worktree:null,base:'',estado:'viva',t:T,hay_cambios:false,observaciones:false,roles:structuredClone(roles),notas:[],pases:[],mensajes:[],acciones:[],guardado:false,pr:null,subido:false,actualizada:Date.now(),proyecto:{},entrevista:false};
    dice('yo',texto);empieza('director','Responder');emitir();return'1'},
  guardar:()=>{M.hay_cambios=false;M.guardado=true;M.worktree=null;const r=M.rama='nexoade/agrega-cupones-de-descuento-482913';dice('nexoade',`Cambios guardados en la rama \`${r}\`. Para traerlos a tu rama actual: \`git merge ${r}\``);diff='';emitir()}};

/* Qué ocurre y cuándo */
const pulsar=sel=>()=>{const b=typeof sel==='string'?W.document.querySelector(sel):sel();b.click()};
const HECHOS=[
  [6.9,pulsar('#enviar')],
  [7.5,cambia(()=>hace('director','Leyó `src/carrito.js`'))],
  [8.4,cambia(()=>{termina('director');dice('director','Voy a sumar cupones al total del carrito:\n\n- Un archivo nuevo con los cupones y su porcentaje.\n- `total` recibe el cupón y descuenta lo que corresponde.\n\nEl Senior lo programa y después lo revisan Seguridad y Revisor.');M.worktree=COPIA;empieza('senior','Implementar')})],
  [11.4,cambia(()=>hace('senior','Leyó `src/carrito.js`'))],
  [12.3,cambia(()=>{diff=NUEVO('src/cupones.js',CUPONES('codigo'));M.hay_cambios=true;hace('senior','Escribió `src/cupones.js`')})],
  [13.8,cambia(()=>{diff=CARRITO+NUEVO('src/cupones.js',CUPONES('codigo'));hace('senior','Editó `src/carrito.js`')})],
  [15.6,cambia(()=>{termina('senior');dice('senior','Agregué los cupones en un archivo aparte y `total` ya los descuenta.');empieza('seguridad','Revisar');empieza('revisor','Revisar')})],
  [16.4,cambia(()=>{hace('seguridad','Leyó `src/cupones.js`');hace('revisor','Leyó `src/carrito.js`')})],
  [17.5,cambia(()=>{termina('seguridad');dice('seguridad','No encontré problemas de seguridad en el cambio.')})],
  [18.4,cambia(()=>{termina('revisor');dice('revisor','Si el cliente compra sin cupón, el total falla.\n\n- `src/cupones.js:7`: `codigo` llega sin valor y `trim` lanza un error.',{alerta:true})})],
  [19.6,pulsar('.hallazgos summary')],
  [21.2,cambia(()=>empieza('senior','Corregir'))],
  [22.3,cambia(()=>{diff=CARRITO+NUEVO('src/cupones.js',CUPONES("codigo = ''"));hace('senior','Editó `src/cupones.js`')})],
  [23.4,cambia(()=>{termina('senior');dice('senior','Sin cupón, el descuento ahora es 0.');empieza('seguridad','Verificar');empieza('revisor','Verificar')})],
  [24.6,cambia(()=>{termina('seguridad');dice('seguridad','El cambio sigue sin problemas de seguridad.');termina('revisor');dice('revisor','Corregido. El total funciona con cupón y sin él.');empieza('tutor','Preparar la explicación')})],
  [25.7,cambia(()=>{termina('tutor');dice('tutor','',{leccion:LECCION});M.estado='espera'})],
  [35.2,pulsar(()=>[...W.document.querySelectorAll('#entrega button')].find(b=>b.textContent==='Guardar en rama'))]];
const chatNuevo=(id,objetivo,hacer)=>{M={...M,id,objetivo,estado:'espera',t:T,hay_cambios:false,guardado:false,rama:'',worktree:null,entrevista:false,notas:[],mensajes:[],acciones:[],actualizada:Date.now()};hacer();emitir();W.eval(`irA('${P}','${id}');document.activeElement.blur()`)};
const grande=v=>W.eval(`{const n=fila([hoja('chats'),17],[hoja('chat'),40],[hoja('agentes','archivos','cambios','prs'),43]);n.h[2].a='${v}';dist.ancha={n,o:[]};todo()}`);
const usa=(id,motor,modelo)=>()=>W.eval(`Object.assign(roles.find(r=>r.id==='${id}'),{motor:'${motor}',modelo:'${modelo}'});menuModelos();panel();document.activeElement.blur()`);
const DUDAS={claros:['problema','usuarios'],plan:'',preguntas:[{pregunta:'¿Quién reserva las horas?',porque:'Define si hace falta crear cuentas.',opciones:['Cada cliente','Solo la recepción']},{pregunta:'¿Quieres avisar antes de la hora?',porque:'Un aviso por correo necesita otro servicio.',opciones:['Sí, por correo','Por ahora no']}]};
HECHOS.push(
  [37.2,()=>chatNuevo('2','Quiero una app para reservar horas en mi peluquería',()=>{M.entrevista=true;dice('yo','Quiero una app para reservar horas en mi peluquería');dice('director','Buena idea. Antes de programar necesito aclarar dos cosas.',{entrevista:DUDAS})})],
  [39.3,pulsar('.opciones button')],[40.1,pulsar(()=>W.document.querySelectorAll('.opciones')[1].children[0])],
  [41.4,()=>{chatNuevo('3','Agrega un buscador de productos',()=>{});W.eval(`irA('${P}',null);menuModelos();document.activeElement.blur()`)}],
  [42.6,usa('director','codex','gpt-6-luna')],[43.2,usa('revisor','gemini','gemini-4-neon')],[43.8,usa('tutor','abiertos','qwen3')],
  [46,()=>{W.document.querySelector('#menu').hidePopover();chatNuevo('3','Agrega un buscador de productos',()=>{M.estado='viva';dice('yo','Agrega un buscador de productos');dice('director','Agregaré un buscador arriba de la lista. El Senior ya empieza.');empieza('senior','Implementar');hace('senior','Leyó `src/productos.js`')})}],
  [47,cambia(()=>{dice('nexoade','`claude-opus-5-6` se quedó sin tokens. Senior sigue con `gpt-6-luna`.');Object.assign(M.roles[1],{motor:'codex',modelo:'gpt-6-luna'})})],
  [48.1,cambia(()=>hace('senior','Editó `src/productos.js`'))],
  [49.8,()=>{chatNuevo('4','Revisa el PR 12',()=>{dice('yo','Revisa el PR 12');dice('seguridad','**No encontré problemas**\n\nEl correo solo llega al cliente del pedido.');dice('revisor','**Pido cambios**\n\nSi el correo falla, el pedido queda a medias.');dice('director','El cambio va bien, pero conviene corregir una cosa antes de fusionarlo: qué pasa cuando el correo no sale.',{prs:[{numero:12,cabeza:'a1b2c3'}]})});grande('prs');W.eval('verPr(12)')}],
  [52.3,()=>W.eval("G.vista='cambios';pintarPRs()")],
  [54.2,()=>{chatNuevo('5','¿Qué producto vendió más?',()=>{dice('yo','¿Qué producto vendió más este mes?');dice('director','La **mochila** es la que más ingresos trajo, aunque los **lápices** vendieron más unidades.')});grande('archivos');W.eval("mostrarArchivo('src/carrito.js').then(()=>document.activeElement.blur())")}],
  [56.4,()=>W.eval("mostrarArchivo('ventas.csv')")]);
// Donde la ventana se apaga un instante para cambiar de función.
const CORTES=[37.2,41.4,46,49.8,54.2],FIN=58.6,CIERRE=62.6;
const ESCRIBE=[4.6,6.4];

/* Cámara: centro que se mira, en puntos de la ventana, y acercamiento */
const TODO=[640,384,1.13],PAR=[782,262,1.72];
const CAMARA=[[3,[640,384,1.05]],[4.2,TODO],[4.4,[560,380,1.75],1.1],[7.1,[500,240,2],1],[10.9,PAR,1.2],[12.1,[782,420,1.72],1.4],[15.8,PAR,1.1],[18.5,[500,390,2.05],1.1],[21.3,[782,470,1.72],1.1],[25.3,[500,285,1.95],1.1],[33.2,[500,540,1.9],1.1],[37.2,[500,300,1.95],.01],[37.3,[500,300,2.02],4],[41.4,[540,285,1.95],.01],[41.5,[540,285,2.02],4],[46,[500,262,1.95],.01],[46.1,[500,262,2.02],3.6],[49.8,[755,290,1.66],.01],[49.9,[755,290,1.7],4],[54.2,[755,450,1.66],.01],[54.3,[755,470,1.7],4]];
const ROTULOS=[[3.3,6.9,'Pide lo que necesitas','blanco'],[7.3,10.9,'El Director arma el encargo','ambar'],[11.1,15.5,'El Senior programa sin tocar tu carpeta','azul'],[15.8,18.4,'Seguridad y Revisor buscan errores','coral'],[18.7,21.2,'Si encuentran uno, lo devuelven','verde'],[21.4,25.4,'El Senior corrige y se revisa otra vez','azul'],[25.8,33,'El Tutor te explica qué cambió','lila'],[33.3,37,'Tú decides si se guarda','blanco'],[37.4,41.2,'¿Solo tienes una idea? Te ayuda a aterrizarla','ambar'],[41.6,45.8,'Cada agente usa el modelo que elijas','blanco'],[46.2,49.6,'Si uno se queda sin tokens, otro sigue','azul'],[50,54,'Revisa los PRs de tu equipo','verde'],[54.4,58.4,'Abre código y documentos sin salir','blanco']];
// [segundo, elemento]: el cursor viaja hasta ahí y pulsa.
const CLICS=[[6.9,()=>W.document.querySelector('#enviar')],[35.2,()=>[...W.document.querySelectorAll('#entrega button')].find(b=>b.textContent.startsWith('Guardar'))]];

const lim=x=>Math.max(0,Math.min(1,x)),suave=x=>{x=lim(x);return x<.5?4*x*x*x:1-(-2*x+2)**3/2},sale=x=>1-(1-lim(x))**4,mezcla=(a,b,x)=>a+(b-a)*x;
function camara(t){let v=CAMARA[0][1];for(const[en,a,dura=1.2]of CAMARA.slice(1)){if(t<en)break;const x=suave((t-en)/dura);v=v.map((n,i)=>mezcla(n,a[i],x))}return v}
let hechos=0,punto=null;
async function preparar(){
  W=app.contentWindow;const oyentes={};
  // grabar.mjs deja este hueco antes de que cargue la interfaz.
  W.avisar=(e,payload)=>oyentes[e]?.({payload});
  W.puente.listo({event:{listen:async(e,f)=>{oyentes[e]=f}},core:{invoke:async(o,d={})=>ordenes[o]?ordenes[o](d):null}});
}
function cuadro(total){const t=total-PROBLEMA;T=t;problema(total);
  while(hechos<HECHOS.length&&HECHOS[hechos][0]<=t)HECHOS[hechos++][1]();
  const d=W.document,tx=d.querySelector('#texto');
  if(t>=ESCRIBE[0]&&t<6.8){const n=Math.round(PEDIDO.length*lim((t-ESCRIBE[0])/(ESCRIBE[1]-ESCRIBE[0])));if(tx.value.length!==n){tx.value=PEDIDO.slice(0,n);tx.dispatchEvent(new W.Event('input'))}}
  // La lección se lee bajando de a poco.
  const hilo=d.querySelector('#hilo');if(t>=25.8&&t<33){window.y0??=hilo.scrollTop;const fin=hilo.scrollHeight-hilo.clientHeight;hilo.scrollTop=mezcla(window.y0,fin,suave((t-28)/3.6))}
  // El arreglo está en el segundo archivo de los cambios.
  const df=d.querySelector('#diff');if(df&&t>21.8&&t<33)df.scrollTop=(df.scrollHeight-df.clientHeight)*suave((t-21.8)/.8);
  for(const a of d.getAnimations()){a.pause();const n=a.effect.getComputedTiming();a.inicio??=t;a.currentTime=n.iterations===Infinity?t*1000:(t-a.inicio)*1000}

  const[cx,cy,s]=camara(t),x0=960-cx*s,y0=462-cy*s,ent=sale((t-2.9)/1),sal=lim((t-FIN+.3)/.3),corte=Math.min(1,...CORTES.map(c=>t<c?lim((c-t)/.22):lim((t-c-.05)/.35)));
  $('ventana').style.transform=`translate(${x0}px,${y0+(1-ent)*70}px) scale(${s})`;$('ventana').style.opacity=ent*(1-sal)*corte;

  const c=CLICS.find(([q])=>t>q-1.1&&t<q+.6);$('cursor').style.opacity=c?lim((t-c[0]+1.1)/.2)*lim((c[0]+.6-t)/.2):0;
  if(c){const b=c[1]();if(b&&t<=c[0]){const r=b.getBoundingClientRect();punto=[r.x+r.width/2,r.y+r.height/2]}
    if(punto){const k=suave((t-c[0]+1.1)/.9),x=mezcla(punto[0]+190,punto[0],k),y=mezcla(punto[1]+60,punto[1],k),p=1-.18*Math.max(0,1-Math.abs(t-c[0])/.12);
      $('cursor').style.transform=`translate(${x0+x*s}px,${y0+y*s}px) scale(${p*1.7})`;$('cursor').style.transformOrigin='0 0'}}

  const r=ROTULOS.find(([a,b])=>t>=a&&t<b),e=$('rotulo');
  if(r){if(e.dataset.x!==r[2]){e.dataset.x=r[2];const i=document.createElement('i');i.style.background=C[r[3]];e.replaceChildren(...(r[3]==='blanco'?[]:[i]),r[2])}const k=sale((t-r[0])/.45);e.style.opacity=k*lim((r[1]-t)/.2);e.style.transform=`translateY(${(1-k)*22}px)`}else e.style.opacity=0;
  $('banda').style.opacity=ent*(1-sal);

  const ls=$('lista');ls.style.opacity=t>FIN?lim((CIERRE-t)/.3):0;[...ls.children].forEach((e,i)=>{const k=sale((t-FIN-.1-i*.16)/.6);e.style.opacity=k;e.style.transform=`translateY(${(1-k)*24}px)`});

  // El logo abre, después del problema, y cierra el video.
  // También es el primer cuadro: es el que GitHub muestra antes de reproducir.
  const tapa=total<.9,fin=t>CIERRE,u=tapa?9:fin?t-CIERRE-.1:t-.1;
  $('portada').style.visibility=tapa||t>=0&&t<3.3||fin?'visible':'hidden';$('portada').style.opacity=tapa?1-lim((total-.6)/.3):fin?1:1-lim((t-2.8)/.4);$('portada').style.background=fin?'none':'#0c0c0c';
  document.querySelectorAll('#portada path').forEach((p,i)=>{p.style.strokeDashoffset=1.01*(1-suave((u-i*.1)/.8));p.style.opacity=u>i*.1?1:0});
  const ver=(id,en)=>{const k=sale((u-en)/.6);$(id).style.opacity=k;$(id).style.transform=`translateY(${(1-k)*24}px)`};
  $('lema').textContent=fin?'Para Linux, con los modelos que ya tienes':'Un equipo de agentes que programa, revisa y te explica';
  $('fin').style.display=$('url').style.display=fin?'':'none';ver('nombre',.55);ver('lema',.8);if(fin){ver('fin',1);ver('url',1.2)}
}

/* El problema: una sola IA llena tu proyecto de cambios que nadie revisó */
const FRASES=[[.9,2.7,'Una IA puede programar por ti'],[2.9,5.5,'Pero cambia tus archivos y nadie la revisa'],[5.7,8.5,'Y te quedas con código que no entiendes']];
const MURO=['-  const usuario = await buscar(id);','+  const usuario = await repo.buscarPorId(id, { cache: true });','+  if (!usuario) return null;','   const pedidos = await listar(usuario);','-  return pedidos;','+  const activos = pedidos.filter((p) => p.estado !== "anulado");','+  return activos.map(normalizar).sort(porFecha);',' }','','+export class GestorDeSesiones extends Base {','+  #tokens = new Map();','+  constructor(opciones = {}) { super(opciones); }','+  renovar(clave) {','+    const previo = this.#tokens.get(clave);','+    this.#tokens.set(clave, { ...previo, visto: Date.now() });','+  }','-function validar(datos) {','-  if (!datos.correo) throw new Error("Falta el correo");','+function validar({ correo, clave } = {}) {','+  return Boolean(correo && clave);',' }','-  await db.guardar(factura);','+  queueMicrotask(() => db.guardar(factura));','+  emisor.emit("factura", factura.id);'];
$('muro').append(...Array.from({length:240},(_,i)=>{const l=MURO[i*7%24===0?8:i%MURO.length],e=document.createElement('div');e.textContent=l||' ';e.className=l[0]==='+'?'mas':l[0]==='-'?'menos':'';return e}));
function problema(t){const p=$('problema');p.style.display=t<PROBLEMA?'':'none';if(t>=PROBLEMA)return;
  const n=4+200*Math.pow(lim(t/8.4),2.1),alto=42;[...$('muro').children].forEach((e,i)=>e.style.opacity=lim(n-i));
  $('muro').style.transform=`translateY(${-Math.max(0,n*alto-980)}px)`;p.style.opacity=1-lim((t-PROBLEMA+.35)/.3);
  const f=FRASES.find(([a,b])=>t>=a&&t<b),e=$('frase');if(!f){e.style.opacity=0;return}
  const k=sale((t-f[0])/.5);e.textContent=f[2];e.style.opacity=k*lim((f[1]-t)/.2);e.style.transform=`translateY(${(1-k)*26}px)`}
const trazo='M469.5 299.5L437 267A68 68 0 0 0 341 267L267 341A68 68 0 0 0 267 437L469.5 639.5';
document.querySelector('#portada svg').innerHTML=[0,90,180,270].map(g=>`<path pathLength="1" d="${trazo}" transform="rotate(${g} 512 512)"/>`).join('');
