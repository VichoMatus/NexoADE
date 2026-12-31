// Terminal dentro de la app. xterm.js dibuja y el shell corre en consola.rs. Cada proyecto tiene las suyas y siguen abiertas al cambiar de chat.

const consolas=[],consolaActiva={};
let xtermListo=null,terminalVista=false,cierreConsola=null;
const cargarXterm=()=>xtermListo??=new Promise((ok,no)=>{const s=h('script',{src:'xterm/xterm.js',onload:ok,onerror:()=>{xtermListo=null;no('No se pudo cargar la terminal.')}});document.head.append(h('link',{rel:'stylesheet',href:'xterm/xterm.css'}),s)});
const deAqui=()=>consolas.filter(c=>c.p===proyecto),consolaVisible=()=>deAqui().find(c=>c.n===consolaActiva[proyecto])||deAqui().at(-1);
function colores(){const v=getComputedStyle(document.documentElement),c=n=>v.getPropertyValue(n).trim();return{background:c('--fondo'),foreground:c('--texto'),cursor:c('--texto'),cursorAccent:c('--fondo'),selectionBackground:'#6fa8f555',black:'#3a3a3a',red:c('--c-coral'),green:c('--c-verde'),yellow:c('--c-ambar'),blue:c('--c-azul'),magenta:c('--c-lila'),cyan:c('--c-cian'),white:'#d0d0d0',brightBlack:'#8b8b8b',brightRed:'#ff9d94',brightGreen:'#86e3ae',brightYellow:'#ffd07a',brightBlue:'#96c1ff',brightMagenta:'#d0b3ff',brightCyan:'#8be0ec',brightWhite:'#ffffff'}}

async function nuevaConsola(id=null){await cargarXterm();const p=proyecto,caja=h('div',{className:'consola'}),term=new Terminal({fontFamily:getComputedStyle(document.documentElement).getPropertyValue('--codigo'),fontSize:13,lineHeight:1.2,cursorBlink:!matchMedia('(prefers-reduced-motion:reduce)').matches,scrollback:5000,...(WINDOWS?{windowsPty:{backend:'conpty',buildNumber:19045}}:{}),theme:colores()}),c={p,id,caja,term,por:'',va:false,titulo:''};
  $('consolas').append(caja);term.open(caja);caja.hidden=false;for(const x of consolas)x.caja.hidden=true;medirConsola(c);
  const canal=new window.__TAURI__.core.Channel;canal.onmessage=d=>{if(d&&d.fin)return quitarConsola(c);const b=new Uint8Array(d);term.write(b,()=>{invoke('consola_dibujado',{n:c.n,bytes:b.length}).catch(()=>{})})};
  try{c.n=await invoke('consola_abrir',{id,proyecto:p,columnas:term.cols,filas:term.rows,canal})}catch(e){term.dispose();caja.remove();throw e}
  consolas.push(c);consolaActiva[p]=c.n;
  // De a un envío por vez: si dos teclas viajaran juntas podrían llegar en otro orden.
  term.onData(t=>{c.por+=t;if(c.va)return;c.va=true;(async()=>{while(c.por){const texto=c.por;c.por='';await invoke('consola_escribir',{n:c.n,texto}).catch(()=>{})}c.va=false})()});
  term.onResize(({cols,rows})=>invoke('consola_medir',{n:c.n,columnas:cols,filas:rows}).catch(()=>{}));
  // Algunos shells cambian el color de fondo: el margen lo sigue.
  const tonos=term._core?._themeService,tono=()=>caja.style.background=tonos.colors.background.css;if(tonos?.onChangeColors){tono();tonos.onChangeColors(tono)}
  term.onTitleChange(t=>{c.titulo=t.trim();pestanasConsola()});
  term.attachCustomKeyEventHandler(e=>{const k=e.key.toLowerCase();if(!e.ctrlKey||e.altKey)return true;
    if(k==='c'&&(e.shiftKey||term.hasSelection())){if(e.type==='keydown'&&term.hasSelection()){e.preventDefault();const t=term.getSelection();copiar(t).then(()=>{term.clearSelection();term.focus()}).catch(error)}return false}
    // Pegar lo hace el navegador, y cambiar de pestaña o de tamaño, la app.
    return!(k==='v'||deLaApp(e))});
  pintarConsolas();return c}
const deLaApp=e=>['tab','+','-','=','_','0'].includes(e.key.toLowerCase());
// Lo mismo que el complemento «fit» de xterm.js: cuántas letras caben.
function medirConsola(c){const l=c.term._core?._renderService?.dimensions?.css?.cell,w=c.caja.clientWidth-24,hh=c.caja.clientHeight-12;if(!l?.width||!l.height||w<20||hh<20)return;const a=Math.max(2,Math.floor(w/l.width)),b=Math.max(1,Math.floor(hh/l.height));if(a!==c.term.cols||b!==c.term.rows)c.term.resize(a,b)}
function quitarConsola(c){const i=consolas.indexOf(c);if(i<0)return;const foco=c.caja.contains(document.activeElement);consolas.splice(i,1);c.term.dispose();c.caja.remove();if(consolaActiva[c.p]===c.n)delete consolaActiva[c.p];pintarConsolas();if(foco)(consolaVisible()?.term||$('texto')).focus()}
async function cerrarConsola(c){if(cierreConsola!==c.n&&await invoke('consola_ocupada',{n:c.n})){cierreConsola=c.n;return pestanasConsola()}cierreConsola=null;invoke('consola_cerrar',{n:c.n}).catch(console.error);quitarConsola(c)}

const nombreConsola=c=>c.titulo.split(/[\\/]/).pop().slice(0,28)||(c.id?'Copia del equipo':'Terminal');
function pestanasConsola(){const v=consolaVisible();$('consolas-lista').replaceChildren(...deAqui().map(c=>h('span',{className:'pestana-consola'+(c===v?' activa':'')},h('button',{type:'button','aria-pressed':c===v,title:c.titulo||nombreConsola(c),onclick:()=>{consolaActiva[proyecto]=c.n;cierreConsola=null;pintarConsolas();c.term.focus()}},nombreConsola(c)),
    h('button',{type:'button',className:'cerrar'+(cierreConsola===c.n?' peligro':''),title:cierreConsola===c.n?'Hay un programa corriendo: se detendrá':'Cerrar','aria-label':'Cerrar terminal',onclick:intentar(()=>cerrarConsola(c))},cierreConsola===c.n?'¿Detener y cerrar?':icono('x')))),
  h('button',{type:'button',className:'icono',title:'Otra terminal','aria-label':'Otra terminal',onclick:intentar(async()=>(await nuevaConsola()).term.focus())},icono('mas')),h('span',{className:'hueco'}),
  h('button',{type:'button',className:'icono',title:'Abrir en la terminal de tu sistema','aria-label':'Abrir en la terminal de tu sistema',onclick:intentar(()=>invoke('terminal',{id:v?.id??null,proyecto}))},icono('afuera')))}
function pintarConsolas(){const v=consolaVisible();for(const c of consolas)c.caja.hidden=c!==v;$('sin-consola').hidden=!!v;pestanasConsola();if(v)medirConsola(v)}
let abriendoConsola=false;
function panelTerminal(){if(!seVe('terminal')||!proyecto){terminalVista=false;return}const otra=terminalVista!==proyecto;terminalVista=proyecto;if(!otra)return;pintarConsolas();
  // Solo al llegar al panel: si la persona cierra la última, no aparece otra sola.
  if(!deAqui().length&&!abriendoConsola){abriendoConsola=true;nuevaConsola().catch(error).finally(()=>abriendoConsola=false)}}

/** Muestra la terminal en la carpeta del proyecto o en la copia del equipo. */
async function irATerminal(id=null,libre=false){abriendoConsola=true;try{mostrar('terminal');const sirve=[];for(const c of deAqui().filter(c=>c.id===id))if(!libre||!await invoke('consola_ocupada',{n:c.n}))sirve.push(c);
    const c=sirve.find(c=>c===consolaVisible())||sirve.at(-1)||await nuevaConsola(id);consolaActiva[proyecto]=c.n;pintarConsolas();c.term.focus();return c}finally{abriendoConsola=false}}
/** Deja un comando escrito, sin ejecutarlo: la persona lo revisa y presiona Enter. */
async function escribirEnTerminal(id,orden){const c=await irATerminal(id,true),t=orden.replace(/[\x00-\x08\x0b-\x1f\x7f]/g,'').trim();
  // Recién abierto, el shell todavía no sabe recibir varias líneas sin ejecutarlas.
  for(let i=0;i<60&&!c.term.modes.bracketedPasteMode;i++)await new Promise(r=>setTimeout(r,50));
  if(!c.term.modes.bracketedPasteMode&&t.includes('\n')){await copiar(t);c.term.focus();throw'Tu shell ejecutaría cada línea al pegarla, así que el comando quedó copiado. Pégalo tú con Ctrl+V cuando quieras.'}
  c.term.paste(t);c.term.focus()}

$('p-terminal').append(h('div',{id:'consolas-lista'}),h('div',{id:'consolas'},h('div',{id:'sin-consola',hidden:true},h('button',{type:'button',className:'borde',onclick:intentar(async()=>(await nuevaConsola()).term.focus())},'Abrir una terminal'))));
// Dentro de la terminal, Ctrl+W, Ctrl+N y las demás son del shell.
$('p-terminal').addEventListener('keydown',e=>{if(e.target.closest('.consola')&&!(e.ctrlKey&&deLaApp(e)))e.stopPropagation()});
new ResizeObserver(()=>requestAnimationFrame(()=>{const c=seVe('terminal')&&consolaVisible();if(c)medirConsola(c)})).observe($('consolas'));
