const COLORES=['verde','lila','ambar','azul','coral','cian'],ESFUERZOS={none:'Sin razonar',low:'Bajo',medium:'Medio',high:'Alto',xhigh:'Muy alto',max:'Máximo',ultra:'Ultra',on:'Razonando'};
const TAREA={director:'Habla contigo y reparte el trabajo. Solo lee.',editor:'Escribe el código en una copia aparte.',junior:'Programa los cambios chicos, para no gastar un modelo caro en ellos. El Director decide cuándo usarlo. Si no lo logra al primer intento, sigue el Senior.',control:'Revisa el cambio y puede devolverlo. Solo lee.',tutor:'Explica lo que hizo el equipo con resúmenes y diagramas. Participa solo en proyectos en modo aprender. Solo lee.',consultor:'Busca en internet lo que el Director le pregunta y trae las fuentes. No ve tu proyecto ni tus archivos. Funciona con modelos de Claude y Codex.',probador:'Mira fotos de tu app web después de cada cambio y lo devuelve si algo se ve mal. Participa solo si las opciones del proyecto dicen cómo abrir la app. Necesita un modelo que acepte imágenes. Solo lee.'};
// Los mismos que acepta `busca` en motor.rs.
const sabeBuscar=m=>m==='claude'||m==='codex';
const pref=(k,v)=>{try{if(v===undefined)return JSON.parse(localStorage.getItem(k));localStorage.setItem(k,JSON.stringify(v))}catch{return null}};
const nombreDe=r=>r.split('/').filter(Boolean).pop()||r;
const colorDe=r=>COLORES[[...r].reduce((a,c)=>(a*31+c.charCodeAt(0))>>>0,7)%COLORES.length];
const siglas=r=>{const n=nombreDe(r),p=n.match(/[A-ZÁÉÍÓÚÑ]?[a-záéíóúñ0-9]+|[A-ZÁÉÍÓÚÑ]+/g)||[n];return(p.length>1?p[0][0]+p[1][0]:n.slice(0,2)).toUpperCase()};
const reloj=t=>`${Math.floor(t/60)}:${String(Math.floor(t%60)).padStart(2,'0')}`;
function hace(ms){const m=(Date.now()-ms)/60000;return m<1?'ahora':m<60?Math.floor(m)+' min':m<1440?Math.floor(m/60)+' h':Math.floor(m/1440)+' d'}

let ajustes={configurado:false,proveedores:[],proyectos:{}},ideas={},respuestas={};
let catalogo=null,roles=[],chats=new Map(),borrados=new Set(),proyectos=pref('proyectos')||[],proyecto=pref('proyecto'),abierto={},borradores=pref('borradores')||{},repos={},diffs={};
let plegado={},confirmar=null,rolSel='director';
if(!proyectos.includes(proyecto))proyecto=proyectos[0]??null;
const clave=()=>proyecto+'|'+(abierto[proyecto]||'');
const chat=()=>chats.get(abierto[proyecto]);
const suyos=p=>[...chats.values()].filter(m=>m.repo===p).sort((a,b)=>(b.actualizada||b.id)-(a.actualizada||a.id));
const ahora=m=>m.estado==='viva'?m.t+(performance.now()-m.recibida)/1000:m.t;
const recibir=m=>{if(borrados.has(m.id))return;m.recibida=performance.now();chats.set(m.id,m)};
const rolDe=(m,id)=>m.roles.find(r=>r.id===id);
const vivas=m=>m.notas.filter(n=>n.fin==null);
let relojError;
const avisoError=$('error');
function error(e){if($('pantalla').hidden&&dist&&!seVe('chat'))mostrar('chat');($('pantalla').hidden?$('pie'):$('pantalla').firstElementChild||$('pantalla')).prepend(avisoError);avisoError.textContent=String(e);avisoError.hidden=false;avisoError.scrollIntoView({block:'nearest'});clearTimeout(relojError);relojError=setTimeout(()=>avisoError.hidden=true,9000)}
const intentar=f=>async(...a)=>{try{await f(...a)}catch(e){error(e?.message||e)}};

// Markdown mínimo, siempre como texto y nunca como HTML.
const MARCAS=/`([^`\n]+)`|\*\*((?:[^*\n]|\*(?!\*))+)\*\*|(?<![\w*])\*(?![\s*])([^*\n]*[^*\s])\*(?![\w*])|!?\[([^\[\]\n]+)\]\(<?((?:[^()\n<>]|\([^()\n]*\))+)>?\)/g;
function linea(t){const r=[];let i=0;for(const m of t.matchAll(MARCAS)){r.push(t.slice(i,m.index),m[1]!=null?enCodigo(m[1]):m[2]!=null?h('strong',{},linea(m[2])):m[3]!=null?h('em',{},linea(m[3])):enlace(m[4],m[5]));i=m.index+m[0].length}r.push(t.slice(i));return r.filter(x=>x!=='')}
// Una ruta larga se muestra solo con su nombre, su línea y su ícono. Completa, al pasar el mouse.
const RUTA=/^((?:[~.\w@+-]*\/)*[\w@.+-]+\.[A-Za-z]\w{0,11})((?::\d[\d,:– -]*)?)$/;
function enCodigo(t){const m=t.match(RUTA);if(!m||!m[1].includes('/')&&!m[2])return h('code',{},t);const e=enlace(m[1].split('/').pop()+m[2],m[1]);e.title=t;return e}
const conIcono=(r,xs)=>/\.[A-Za-z]\w*$/.test(r)?[iconoArchivo(r),h('span',{},xs)]:xs;
// Un archivo del proyecto se abre en el visor. Lo demás muestra solo su texto, con la dirección al pasar el mouse.
function enlace(texto,url){let r=url.replace(/^file:\/\//,'').replace(/#.*$/,'').replace(/(:\d+){1,2}$/,'');try{r=decodeURIComponent(r)}catch{}
  const b=[chat()?.worktree,proyecto].find(b=>b&&r.startsWith(b+'/'));r=b?r.slice(b.length+1):/^([a-z][\w+.-]*:|\/|~|$)/i.test(r)?null:r.replace(/^\.\//,'');
  if(/^https?:\/\/[^\s]+$/i.test(url))return h('button',{type:'button',className:'enlace',title:url,onclick:intentar(()=>invoke('abrir_enlace',{url}))},linea(texto));
  const xs=conIcono(r||url,[texto]),clase='enlace'+(xs.length>1?' ficha':'');
  return r&&!r.split('/').includes('..')?h('button',{type:'button',className:clase,title:r,onclick:()=>mostrarArchivo(r)},xs):h('span',{className:clase,title:url},xs)}

/* Pestañas */
function aviso(p){const ms=suyos(p);return ms.some(m=>m.estado==='viva')?['azul','Agentes trabajando',' late']:ms.some(m=>m.estado==='error')?['coral','Un chat necesita atención','']:ms.some(m=>m.hay_cambios)?['ambar','Hay cambios por guardar','']:null}
function pestanas(){$('pestanas').replaceChildren(...proyectos.map(p=>{const a=aviso(p);return h('div',{className:'pestana'+(p===proyecto?' activa':''),onauxclick:e=>{if(e.button===1)cerrar(p)}},
  h('button',{role:'tab','aria-selected':p===proyecto,title:p,onclick:()=>irA(p)},h('span',{className:'sigla',c:colorDe(p)},siglas(p)),h('span',{},nombreDe(p)),a&&h('span',{className:'punto'+a[2],c:a[0],title:a[1]})),
  h('button',{className:'cerrar','aria-label':'Cerrar '+nombreDe(p),onclick:()=>cerrar(p)},icono('x')))}))}
function guardarBorrador(){borradores[clave()]=$('texto').value}
const medirTexto=()=>{const t=$('texto');t.style.height='auto';t.style.height=t.scrollHeight+'px'};
function irA(p,id=abierto[p]){if(!ajustes.configurado)return;avisoError.hidden=true;$('pantalla').hidden=true;$('cuerpo').hidden=false;guardarBorrador();proyecto=p;abierto[p]=id;confirmar=null;pref('proyecto',p);pref('proyectos',proyectos);$('texto').value=borradores[clave()]||'';medirTexto();$('fuera').hidden=true;verAdjuntos();hiloFirma='';if(!seVe('chat'))mostrar('chat');todo();
  if(p){leerRepo();leerSkills()}if(p&&!ajustes.proyectos[p])return formatoProyecto(p);$('texto').focus()}
function cerrar(p){if(suyos(p).some(m=>m.estado==='viva'))return error(`Hay agentes trabajando en ${nombreDe(p)}. Detenlos antes de cerrar la pestaña.`);
  const i=proyectos.indexOf(p);proyectos=proyectos.filter(x=>x!==p);irA(p===proyecto?proyectos[Math.min(i,proyectos.length-1)]??null:proyecto)}
const abrir=intentar(async()=>{const p=await invoke('elegir_proyecto');if(!p)return;if(!proyectos.includes(p))proyectos.push(p);irA(p)});

/* Chats */
function lado(){if(!proyecto)return $('lado').replaceChildren(h('p',{className:'tenue'},'Abre una carpeta para empezar.'));const ms=suyos(proyecto),act=chat();
  $('lado').replaceChildren(h('button',{className:'nuevo',title:'Ctrl+N',onclick:()=>irA(proyecto,null)},icono('nuevo'),'Chat nuevo'),...(ms.length?ms.map(m=>{const q='borrar'+m.id;
    return h('div',{className:'fila'+(m===act?' activa':'')},h('button',{title:m.objetivo,'aria-current':m===act,onclick:()=>irA(proyecto,m.id)},m.estado==='viva'?h('span',{className:'punto late',c:'azul'}):m.estado==='error'?h('span',{className:'punto',c:'coral'}):m.hay_cambios?h('span',{className:'punto',c:'ambar'}):null,h('span',{className:'titulo'},m.objetivo),h('time',{},hace(m.actualizada||+m.id))),
      m.estado==='viva'?null:h('button',{className:'cerrar'+(confirmar===q?' peligro':''),title:m.hay_cambios?'Borra el chat y sus cambios sin guardar':'Borra el chat','aria-label':'Borrar chat',onclick:intentar(async()=>{if(confirmar!==q){confirmar=q;return lado()}confirmar=null;await invoke('borrar',{id:m.id});borrados.add(m.id);chats.delete(m.id);if(abierto[proyecto]===m.id)irA(proyecto,null);else todo()})},confirmar===q?'¿Borrar?':icono('x')))}):[h('p',{className:'tenue'},'Aún no hay chats en este proyecto.')]))}

/* Conversación */
let hiloFirma='',pegado=true;
// Si estabas al final del chat, sigues al final aunque cambie el espacio disponible.
let altura=0;
$('hilo').onscroll=()=>{const e=$('hilo'),y=e.scrollTop;if(!e.clientHeight)return;pegado=e.scrollHeight-y-e.clientHeight<60||pegado&&y>=altura;altura=y};
new ResizeObserver(()=>{if(pegado)$('hilo').scrollTop=$('hilo').scrollHeight}).observe($('hilo'));
// El mensaje como lo escribió el agente, en Markdown, con lo que se ve aparte del texto.
function textoDe(s){const l=s.leccion,e=s.entrevista,sin=x=>x.filter(Boolean).join('\n\n');
  if(l)return sin(['# '+l.titulo,l.resumen,...l.pasos.map(p=>`**${p.agente}:** ${p.que} ${p.porque}`),...l.codigo.map(c=>`${c.archivo}\n\`\`\`\n${c.codigo}\n\`\`\`\n${c.explicacion}`),...l.conceptos.map(c=>`**${c.nombre}:** ${c.explicacion}`)]);
  return e?sin([s.texto,e.plan||e.preguntas.map((q,i)=>`${i+1}. ${q.pregunta}`).join('\n')]):s.texto}
function hilo(){const m=chat(),e=$('hilo');document.querySelector('main').classList.toggle('vacio',!m);$('saludo').hidden=!!m;
  if(!m){$('saludo').replaceChildren(...(proyecto?['¿Qué construimos en ',h('strong',{},nombreDe(proyecto)),'?']:['Abre un proyecto para empezar']));return}
  const v=vivas(m),ult=n=>m.acciones.findLast(a=>a.rol===n.rol&&a.t>=n.inicio)?.texto.split('\n')[0].replaceAll('`','')||n.texto;
  const f=[m.id,m.mensajes.length,m.estado,m.mensajes.findLast(s=>s.rol==='yo')?.skills?.length,v.map(n=>n.rol+ult(n))].join();if(f===hiloFirma)return;if(!hiloFirma.startsWith(m.id)){pegado=true;altura=0}hiloFirma=f;
  const largo=s=>s?.leccion||s?.entrevista;
  e.replaceChildren(...m.mensajes.map((s,i)=>{const r=rolDe(m,s.rol);if(s.rol==='yo')return h('article',{className:'msj yo'},s.imagenes?.length?h('div',{className:'fotos'},...s.imagenes.map(n=>fotoDe(m.id,n))):null,botonCopiar(s.texto,'Copiar mensaje'),...plegable(s.texto,m.id+'/'+i),s.skills?.length?h('ul',{className:'usadas','aria-label':'Skills usadas'},...s.skills.map(u=>h('li',{title:u.porque},icono('skill'),u.nombre))):null);
    if(!r)return h('article',{className:'msj sistema'+(s.alerta?' alerta':'')},documento(s.texto),botonCopiar(s.texto,'Copiar mensaje'));
    return h('article',{className:'msj'+(s.alerta?' alerta':''),c:r.color},h('header',{},h('span',{className:'punto'}),r.nombre,s.alerta?' devolvió el trabajo':'',botonCopiar(textoDe(s),'Copiar mensaje')),s.leccion?leccion(s.leccion,m.id+'/'+i):['control','probador'].includes(r.tipo)?revision(s.texto,m.id+'/'+i):documento(s.texto),s.imagenes?.length?h('div',{className:'fotos'},...s.imagenes.map(n=>fotoDe(m.id,n))):null,s.entrevista?entrevista(m,s.entrevista,i):null,...(s.prs?.length?respuestasPr(m,i):[]))}),
    ...(v.length?[h('div',{className:'trabajando','aria-live':'polite'},...v.map(n=>{const r=rolDe(m,n.rol);return h('button',{c:r.color,onclick:()=>{plegado[m.id+r.id]=false;mostrar('agentes')}},h('span',{className:'punto late'}),h('span',{},`${r.nombre}: ${ult(n)}`))}))]:[]));
  // Una explicación o un plan se leen desde el principio, no desde el final.
  if(pegado){const u=e.lastElementChild;if(largo(m.mensajes.at(-1))&&!v.length&&u.offsetHeight>e.clientHeight-60){pegado=false;altura=1e9;e.scrollTop=u.offsetTop-e.offsetTop-16}else e.scrollTop=e.scrollHeight}}

/* Entrevista sobre una idea */
const TEMAS=['problema','usuarios','alcance','pantallas','datos','tecnología','límites','riesgos'];
const mandar=(m,texto,entrevista)=>intentar(()=>invoke('enviar',{id:m.id,proyecto:m.repo,texto,entrevista}))();
function entrevista(m,e,i){const activa=i===m.mensajes.length-1&&m.estado!=='viva',k=m.id+'/'+i,rs=respuestas[k]??=e.preguntas.map(()=>({ops:[],texto:''}));
  const dicho=r=>[...r.ops,r.texto.trim()].filter(Boolean).join('. ');
  const temas=h('ul',{className:'temas','aria-label':'Temas de la idea'},...TEMAS.map(t=>{const ok=e.claros.includes(t)||!!e.plan;return h('li',{className:ok?'claro':'',title:ok?'Ya está claro':'Falta aclararlo'},ok?icono('ok'):null,t)}));
  if(e.plan)return h('div',{className:'entrevista'},temas,h('div',{className:'plan'},documento(e.plan)),activa?h('div',{className:'acciones'},h('button',{className:'blanco',onclick:()=>mandar(m,'Me gusta el plan. Construye la primera etapa.',false)},'Construir la primera etapa'),h('span',{className:'nota'},'O escribe abajo qué cambiarías.')):null);
  if(!activa)return h('div',{className:'entrevista'},temas,h('ol',{className:'preguntas'},...e.preguntas.map(q=>h('li',{},h('strong',{},linea(q.pregunta))))));
  const enviar=h('button',{type:'submit',className:'blanco'},'Enviar respuestas'),revisar=()=>enviar.disabled=!rs.some(dicho);revisar();
  return h('form',{className:'entrevista',onsubmit:ev=>{ev.preventDefault();mandar(m,e.preguntas.map((q,j)=>`${q.pregunta}\n${dicho(rs[j])||'No lo sé, propón tú.'}`).join('\n\n'),true)}},temas,
    h('ol',{className:'preguntas'},...e.preguntas.map((q,j)=>h('li',{},h('strong',{},linea(q.pregunta)),h('p',{className:'tenue'},linea(q.porque)),
      q.opciones.length?h('div',{className:'opciones'},...q.opciones.map(o=>h('button',{type:'button','aria-pressed':rs[j].ops.includes(o),onclick:ev=>{const x=rs[j].ops,y=x.indexOf(o);y<0?x.push(o):x.splice(y,1);ev.currentTarget.setAttribute('aria-pressed',y<0);revisar()}},o))):null,
      h('input',{className:'entrada',value:rs[j].texto,placeholder:q.opciones.length?'Otra respuesta o más detalles':'Tu respuesta','aria-label':'Respuesta a: '+q.pregunta,oninput:ev=>{rs[j].texto=ev.target.value;revisar()}})))),
    h('div',{className:'acciones'},enviar,h('button',{type:'button',onclick:()=>mandar(m,'Avanza con lo que sabes y muéstrame el plan. Decide tú lo que falte.',true)},'Ir directo al plan')))}
// Tablas de Markdown. Lo que venga pegado antes o después sigue siendo texto.
const celdas=l=>{const r=[''];let cod=false;for(let i=0,t=l.trim().replace(/^\|/,'').replace(/(?<!\\)\|$/,'');i<t.length;i++){if(t[i]==='\\'&&t[i+1]==='|'){r[r.length-1]+='|';i++}else if(t[i]==='|'&&!cod)r.push('');else{if(t[i]==='`')cod=!cod;r[r.length-1]+=t[i]}}return r.map(x=>x.trim())};
function tabla(l){const ls=l.split('\n'),i=ls.findIndex((x,j)=>j&&ls[j-1].includes('|')&&/^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/.test(x)&&celdas(x).length===celdas(ls[j-1]).length&&x.includes('|'));if(i<1)return null;
  let f=i+1;while(f<ls.length&&ls[f].includes('|'))f++;const lado=celdas(ls[i]).map(c=>/^-+:$/.test(c)?'text-align:right':/^:-+:$/.test(c)?'text-align:center':''),fila=(x,t)=>{const c=celdas(x);return h('tr',{},...lado.map((s,j)=>h(t,{style:s},...linea(c[j]||''))))};
  return[...documento(ls.slice(0,i-1).join('\n')),h('div',{className:'tabla-chat'},h('table',{},h('thead',{},fila(ls[i-1],'th')),h('tbody',{},...ls.slice(i+1,f).map(x=>fila(x,'td'))))),...documento(ls.slice(f).join('\n'))]}
const documento=t=>t.split(/^```[^\n]*\n([\s\S]*?)^```[ \t]*$/m).flatMap((b,i)=>i%2?[bloque(b.trimEnd())]:b.split(/\n[ \t]*\n|\n(?=[ \t]*(?:#{1,6}\s|[-*]\s|\d+[.)]\s|-{3,}[ \t]*(?:\n|$)))|(?<=^[ \t]*(?:#{1,6}\s.*|-{3,}[ \t]*))\n/m).filter(l=>l.trim()).flatMap(l=>{const tb=tabla(l);if(tb)return tb;const c=l.match(/^\s*#{1,6}\s+([\s\S]*)/),v=l.match(/^(\s*)([-*]|\d+[.)])\s+([\s\S]*)/);
  return /^\s*(-{3,}|\*{3,}|_{3,})\s*$/.test(l)?h('hr'):c?h('h3',{},linea(c[1])):v?h('div',{className:'vineta',style:`margin-left:${Math.min(v[1].length,6)*8}px`},h('span',{},/\d/.test(v[2])?v[2]:'•'),h('p',{},linea(v[3].replace(/\n\s+/g,'\n')))):h('p',{},linea(l.trim()))}));

/* Explicaciones del Tutor */
function leccion(l,k){const q=l.pregunta,marcar=()=>{const n=respuestas[k];op.forEach((b,i)=>{b.disabled=n!=null;b.className=n==null?'':i===q.correcta?'bien':i===n?'mal':''});nota.hidden=n==null;nota.replaceChildren(h('strong',{},n===q.correcta?'Correcto. ':'No era esa. '),...linea(q.explicacion))};
  const nota=h('p',{role:'status'}),op=q.opciones.map((o,i)=>h('button',{type:'button',onclick:()=>{respuestas[k]=i;marcar()}},...linea(o)));marcar();
  return h('div',{className:'leccion'},h('h2',{},l.titulo),documento(l.resumen),l.diagrama.nodos.length?diagrama(l.diagrama):null,
    l.pasos.length?[h('h3',{},'Qué hizo cada agente'),h('ul',{className:'pasos'},...l.pasos.map(p=>{const r=roles.find(r=>r.nombre===p.agente);return h('li',{c:r?.color||'cian'},h('span',{className:'punto'}),h('div',{},h('strong',{},p.agente),h('p',{},...linea(p.que)),h('p',{className:'tenue'},...linea(p.porque))))}))]:null,
    l.codigo.length?[h('h3',{},'El código clave'),...l.codigo.map(c=>h('figure',{},h('figcaption',{},c.archivo),bloque(c.codigo),h('p',{},...linea(c.explicacion))))]:null,
    l.conceptos.length?[h('h3',{},'Para llevarte'),h('dl',{},...l.conceptos.flatMap(c=>[h('dt',{},...linea(c.nombre)),h('dd',{},...linea(c.explicacion))]))]:null,
    op.length?[h('h3',{},'¿Quedó claro?'),h('p',{},...linea(q.enunciado)),h('div',{className:'quiz'},...op),nota]:null)}
function s(tag,props,...hijos){const e=document.createElementNS('http://www.w3.org/2000/svg',tag);for(const[k,v]of Object.entries(props))e.setAttribute(k,v);e.append(...hijos);return e}
// Una columna en orden: las flechas al siguiente paso bajan y las demás rodean por la derecha.
function diagrama(d){const limpio=(t,n)=>{t=t.replaceAll('`','');return t.length>n?t.slice(0,n-1)+'…':t},N=d.nodos.map(n=>({...n,t:limpio(n.texto,42)})),pos=new Map(N.map((n,i)=>[n.id,i])),A=Math.max(150,...N.map(n=>n.t.length*7.4+32)),H=38,G=36,y=i=>2+i*(H+G),out=[];let W=A+4,carril=0;const usados=new Set,letreros=[];
  for(const f of d.flechas){const a=pos.get(f.de),b=pos.get(f.a),t=limpio(f.texto,30);if(a==null||b==null)continue;
    if(b===a+1&&!usados.has(a)){usados.add(a);const x=A/2,y1=y(a)+H,y2=y(b);out.push(s('path',{class:'fl',d:`M${x} ${y1+3}V${y2-3}M${x-4} ${y2-8}L${x} ${y2-3}L${x+4} ${y2-8}`}));if(t){out.push(s('text',{class:'et',x:x+12,y:(y1+y2)/2+4},t));W=Math.max(W,x+16+t.length*6.8)}}
    else{const k=34+carril++*20,y1=y(a)+H/2+5,y2=y(b)+H/2-5,x=A+5;out.push(s('path',{class:'fl',d:`M${x} ${y1}C${x+k} ${y1} ${x+k} ${y2} ${x} ${y2}M${x+5} ${y2-5}L${x} ${y2}L${x+6} ${y2+4}`}));let ly=(y1+y2)/2+4;while(letreros.some(z=>Math.abs(z-ly)<16))ly+=16;letreros.push(ly);if(t){const lx=x+k*.75+8;out.push(s('text',{class:'et',x:lx,y:ly},t));W=Math.max(W,lx+t.length*6.8+4)}else W=Math.max(W,x+k)}}
  const alto=Math.max(y(N.length-1)+H+2,...letreros.map(z=>z+6)),txt=N.map(n=>n.t).join(', luego ');
  return h('figure',{className:'diagrama'},s('svg',{viewBox:`0 0 ${W} ${alto}`,style:`width:${W}px`,role:'img','aria-label':'Diagrama: '+txt},...N.map((n,i)=>s('g',{class:n.cambio?'nodo cambio':'nodo'},s('rect',{x:2,y:y(i),width:A,height:H,rx:9}),s('text',{x:A/2+2,y:y(i)+H/2+4.5,'text-anchor':'middle'},n.t))),...out),N.some(n=>n.cambio)?h('figcaption',{},h('span',{className:'muestra'}),'Lo que cambió ahora'):null)}

// Un registro pegado no debe ocupar todo el chat.
const desplegados=new Set;
// De una revisión se lee el resumen; el detalle es para quien corrige y queda plegado. Las antiguas traían «ruta: problema» sin viñeta.
function revision(t,k){t=t.replace(/^((?:[~.\w@+-]*\/)*[\w@.+-]+\.[A-Za-z]\w*(?::\d[\d,– -]*)?): /gm,'- `$1`: ');const i=t.search(/^- `/m);if(i<0)return documento(t);
  const n=t.match(/^- `/gm).length,d=h('details',{className:'hallazgos',open:desplegados.has(k),ontoggle:()=>d.open?desplegados.add(k):desplegados.delete(k)},h('summary',{},n===1?'Ver la observación':`Ver las ${n} observaciones`),...documento(t.slice(i)));return[...documento(t.slice(0,i)),d]}
function plegable(t,k){const p=h('p',{},t);if(t.length<900&&t.split('\n').length<13)return[p];const b=h('button',{className:'mas-texto',onclick:()=>{desplegados.has(k)?desplegados.delete(k):desplegados.add(k);ver();if(!desplegados.has(k))p.scrollIntoView({block:'nearest'})}}),
  ver=()=>{const ab=desplegados.has(k);p.className=ab?'':'corto';b.textContent=ab?'Ver menos':'Ver más';b.setAttribute('aria-expanded',ab)};ver();return[p,b]}
const fotos=new Map;
function fotoDe(id,n){const k=id+'/'+n,i=h('img',{alt:'Imagen adjunta'}),b=h('button',{className:'foto',title:'Ver la imagen',onclick:()=>verFoto(i.src)},i);
  if(!fotos.has(k))fotos.set(k,invoke('imagen',{id,nombre:n}).then(d=>URL.createObjectURL(new Blob([d]))));fotos.get(k).then(u=>i.src=u,()=>{fotos.delete(k);b.replaceChildren('Imagen no disponible');b.disabled=true});return b}
function verFoto(src){const d=h('div',{id:'foto',popover:'auto',onclick:()=>d.hidePopover(),ontoggle:e=>e.newState==='closed'&&d.remove()},h('img',{src,alt:'Imagen adjunta'}));document.body.append(d);d.showPopover()}

/* Pantallas de configuración */
const remoto=p=>!/^https?:\/\/(localhost|127\.0\.0\.1|\[::1\])(:|\/|$)/.test(p.url);
const SERVICIOS=[['OpenRouter','https://openrouter.ai/api/v1'],['Qwen (Alibaba Cloud)','https://dashscope-intl.aliyuncs.com/compatible-mode/v1'],['DeepSeek','https://api.deepseek.com/v1'],['llama.cpp en este equipo','http://localhost:8080/v1'],['Otro','']];
let otroAbierto=false;
function otroServidor(listo){const d={nombre:SERVICIOS[0][0],url:SERVICIOS[0][1],clave:''},n=h('input',{value:d.nombre,maxLength:40,required:true,oninput:e=>d.nombre=e.target.value}),u=h('input',{value:d.url,required:true,spellcheck:false,placeholder:'https://ejemplo.com/v1',oninput:e=>d.url=e.target.value}),b=h('button',{className:'borde'},'Conectar');
  const tipo=h('select',{onchange:e=>{const[a,x]=SERVICIOS[e.target.value];d.nombre=n.value=a==='Otro'?'':a;d.url=u.value=x}},...SERVICIOS.map(([t],i)=>h('option',{value:i},t)));
  return h('details',{className:'otro',open:otroAbierto,ontoggle:e=>otroAbierto=e.target.open},h('summary',{},'Conectar otro servicio o servidor'),h('p',{className:'nota'},'Sirve cualquiera compatible con la API de OpenAI. La clave se guarda solo en este equipo, en un archivo que únicamente tu usuario puede leer.'),
    h('form',{onsubmit:intentar(async e=>{e.preventDefault();if(b.disabled)return;b.disabled=true;b.textContent='Comprobando';try{const id=await invoke('agregar_servidor',d);otroAbierto=false;await buscarModelos('abiertos');listo(id)}finally{b.disabled=false;b.textContent='Conectar'}})},campo('o-tipo','Servicio',tipo),campo('o-nombre','Nombre',n),campo('o-url','Dirección',u),campo('o-clave','Clave de API, si la pide',h('input',{type:'password',autocomplete:'off',oninput:e=>d.clave=e.target.value})),h('div',{className:'acciones'},b)))}
/* Versiones */
let nueva=null,actual=null,instalando=false;
async function buscarVersion(){nueva=await invoke('buscar_version');const b=$('nueva');b.hidden=!nueva;if(nueva){b.title='Actualizar a '+nueva.version;b.replaceChildren(icono('arriba'),h('span',{},b.title))};return nueva}
function verVersion(){const b=h('button',{className:'blanco',disabled:instalando,onclick:async()=>{instalando=true;b.disabled=true;b.textContent='Descargando';guardarBorrador();pref('borradores',borradores);try{await invoke('actualizar')}catch(e){error(e);b.disabled=false;b.textContent='Actualizar y reabrir'}finally{instalando=false}}},instalando?'Descargando':'Actualizar y reabrir');
  pantalla({salir},h('h1',{},'NexoADE '+nueva.version+' está disponible'),h('p',{className:'tenue'},`Tienes la ${actual.version}. Tus chats, ajustes y proyectos se conservan.`),h('div',{className:'notas'},documento(nueva.notas)),h('div',{className:'acciones'},b,h('button',{onclick:salir},'Más tarde')))}
function verNovedades(){pantalla({salir:inicio},h('h1',{},'NexoADE se actualizó a la '+actual.version),h('div',{className:'notas'},documento(actual.notas)),h('div',{className:'acciones'},h('button',{className:'blanco',onclick:inicio},'Continuar')))}
function avisosVersion(){const b=h('button',{type:'button',className:'borde',onclick:async()=>{b.disabled=true;b.textContent='Buscando';try{if(await buscarVersion())return verVersion();b.textContent='Tienes la última versión'}catch(e){error(e);b.textContent='Buscar versión nueva'}b.disabled=false}},'Buscar versión nueva');
  return h('fieldset',{className:'seccion'},h('legend',{},'Actualizaciones'),h('label',{className:'opcion'},h('input',{type:'checkbox',checked:!ajustes.sin_avisos,onchange:e=>ajustes.sin_avisos=!e.target.checked}),h('span',{},h('strong',{},'Avisarme cuando haya una versión nueva'),h('span',{className:'tenue'},'Consulta GitHub al abrir y cada seis horas. Nada se instala sin que lo aceptes.'))),h('div',{className:'lugar version'},b,h('span',{className:'tenue'},'Usas NexoADE '+actual.version)))}
$('nueva').onclick=verVersion;
// Sin conexión no hay nada que avisar: se volverá a intentar más tarde.
const avisarVersion=()=>{if(ajustes.configurado&&!ajustes.sin_avisos)buscarVersion().catch(()=>{})};
setInterval(avisarVersion,6*3600e3);

/* Relevo: quién sigue cuando a un modelo se le acaban los tokens */
const relevoDe=p=>{const m=p.modelos.find(m=>m.id==='claude-sonnet-5-6')||p.modelos[0];return{motor:p.id,modelo:m.id,esfuerzo:m.normal}};
// A cada programa recién conectado se le propone uno. Después, la lista es de la persona: puede repetir programa, reordenar y quitar.
function ordenarRelevos(){const antes=JSON.stringify([ajustes.relevos,ajustes.relevos_vistos]),v=(ajustes.relevos||[]).filter(r=>ajustes.proveedores.includes(r.motor)),vistos=(ajustes.relevos_vistos||[]).filter(x=>ajustes.proveedores.includes(x)),hay=conectados().filter(p=>p.modelos.length);
  ajustes.relevos=[...v,...hay.filter(p=>!vistos.includes(p.id)&&!v.some(r=>r.motor===p.id)).map(relevoDe)];ajustes.relevos_vistos=[...new Set([...vistos,...hay.map(p=>p.id)])];return JSON.stringify([ajustes.relevos,ajustes.relevos_vistos])!==antes}
function relevos(elegidos){ajustes.relevos??=[];const lista=h('div',{}),mismo=(a,b)=>a.motor===b.motor&&a.modelo===b.modelo,esta=(motor,modelo)=>ajustes.relevos.some(r=>mismo(r,{motor,modelo}));
  const pinta=()=>{const xs=ajustes.relevos.filter(r=>elegidos.has(r.motor)),libres=(catalogo||[]).filter(p=>elegidos.has(p.id)).map(p=>[p,p.modelos.filter(m=>!esta(p.id,m.id))]).filter(([,ms])=>ms.length);
    const mas=h('select',{'aria-label':'Agregar un relevo',onchange:e=>{const[motor,...id]=e.target.value.split('|'),m=catalogo.find(p=>p.id===motor).modelos.find(m=>m.id===id.join('|'));ajustes.relevos.push({motor,modelo:m.id,esfuerzo:m.normal});pinta();lista.querySelector('.mas-relevo')?.focus()}},h('option',{value:''},'Agregar un modelo'),...libres.map(([p,ms])=>h('optgroup',{label:p.nombre},...ms.map(m=>h('option',{value:p.id+'|'+m.id},m.nombre)))));mas.className='mas-relevo';
    lista.replaceChildren(...[h('ol',{className:'relevos'},...xs.map((r,i)=>{const p=catalogo?.find(p=>p.id===r.motor),de=p?.nombre||r.motor,m=p?.modelos.find(m=>m.id===r.modelo),nombre=m?.nombre||r.modelo;
      return h('li',{},h('div',{},h('span',{className:'nombre-relevo',title:nombre},nombre),h('span',{className:'tenue'},de+(p&&!m?', no disponible':'')),
        h('button',{type:'button',className:'icono',disabled:!i,title:'Subir','aria-label':`Subir ${nombre} de ${de}`,onclick:()=>{const t=ajustes.relevos,a=t.indexOf(r),b=t.indexOf(xs[i-1]);[t[a],t[b]]=[t[b],t[a]];pinta()}},icono('arriba')),
        h('button',{type:'button',className:'icono',title:'Quitar','aria-label':`Quitar ${nombre} de ${de}`,onclick:()=>{ajustes.relevos=ajustes.relevos.filter(x=>x!==r);pinta()}},icono('x'))))})),
      xs.length?null:h('p',{className:'nota'},'Sin modelos en la lista, el trabajo se detiene cuando se acaban los tokens.'),libres.length?mas:null].filter(Boolean))};
  pinta();lista.hidden=!!ajustes.sin_relevo;
  return h('fieldset',{className:'seccion'},h('legend',{},'Si un modelo se queda sin tokens'),h('label',{className:'opcion'},h('input',{type:'checkbox',checked:!ajustes.sin_relevo,onchange:e=>{ajustes.sin_relevo=!e.target.checked;lista.hidden=!e.target.checked}}),h('span',{},h('strong',{},'Seguir con otro automáticamente'),h('span',{className:'tenue'},'El primero de la lista con tokens retoma el trabajo en la misma copia. Puedes poner varios del mismo programa: se salta los que comparten el cupo agotado. El agotado se vuelve a probar a los 30 minutos.'))),lista)}
const guardarAjustes=()=>invoke('guardar_ajustes',{ajustes});
const conectados=()=>catalogo?.filter(p=>ajustes.proveedores.includes(p.id))||[];
const enEquipo=()=>roles.filter(r=>r.activo&&(r.tipo!=='tutor'||ajustes.proyectos[proyecto]?.aprender)&&(r.tipo!=='probador'||ajustes.proyectos[proyecto]?.abrir?.trim()&&ajustes.proyectos[proyecto]?.direccion?.trim())&&(r.tipo!=='consultor'||sabeBuscar(r.motor)&&ajustes.proveedores.includes(r.motor)));
// Cada pantalla dice cómo se cierra; sin eso, como en la configuración inicial, no se puede saltar. `sucia` avisa si hay cambios sin guardar.
let cierre=null;
function cerrarPantalla(){if(!cierre)return;const {salir:f,sucia}=cierre;if(!sucia?.())return f();
  const d=$('salida'),seguir=h('button',{className:'blanco',onclick:()=>d.close()},'Seguir editando');
  d.replaceChildren(h('h2',{id:'salida-titulo'},'¿Salir sin guardar?'),h('p',{className:'tenue'},'Se perderá lo que cambiaste en esta pantalla.'),h('div',{className:'acciones'},seguir,h('button',{className:'peligro',onclick:()=>{d.close();f()}},'Salir sin guardar')));d.showModal();seguir.focus()}
document.addEventListener('keydown',e=>{if(e.key!=='Escape'||e.isComposing||e.defaultPrevented||$('pantalla').hidden||document.querySelector('dialog[open],:popover-open'))return;e.preventDefault();cerrarPantalla()});
// Un apartado a la vez. Recuerda el último de cada pantalla, también cuando se vuelve a dibujar.
const apartado={};
function apartados(k,xs){const menu=h('nav',{'aria-label':'Apartados'}),partes=xs.map(([,...hijos])=>h('section',{},...hijos)),ver=i=>{apartado[k]=i;partes.forEach((p,j)=>p.hidden=i!==j);[...menu.children].forEach((b,j)=>b.setAttribute('aria-current',i===j))};
  menu.append(...xs.map(([t],i)=>h('button',{type:'button',onclick:()=>{ver(i);$('pantalla').scrollTop=0}},t)));ver(apartado[k]||0);return h('div',{className:'apartados'},menu,h('div',{},...partes))}
function pantalla(alCerrar,...hijos){cierre=alCerrar;if(cierre)hijos.unshift(h('button',{type:'button',className:'cerrar',title:'Cerrar (Esc)','aria-label':'Cerrar',onclick:cerrarPantalla},h('kbd',{},'Esc'),icono('x')));$('menu').matches(':popover-open')&&$('menu').hidePopover();$('cuerpo').hidden=true;$('pantalla').hidden=false;$('pantalla').replaceChildren(h('div',{},...hijos));$('pantalla').scrollTop=0}
function salir(){cierre=null;avisoError.hidden=true;$('pantalla').hidden=true;$('cuerpo').hidden=false;hiloFirma='';todo();proyecto&&$('texto').focus()}
const opcion=(name,value,actual,titulo,texto,alCambiar)=>h('label',{className:'opcion'},h('input',{type:'radio',name,value,checked:value===actual,onchange:()=>alCambiar(value)}),h('span',{},h('strong',{},titulo),h('span',{className:'tenue'},texto)));
const FORMATOS={propio:['Propio','Es tuyo y trabajas solo. Soluciones simples y directas.'],grupal:['Grupal','Lo comparten varias personas. Cambios acotados que no pisan el trabajo del resto.'],estudio:['Curso o estudio','Código que puedas entender y defender en una entrega.'],trabajo:['Trabajo o cliente','Prioriza la estabilidad y avisa antes de cambiar algo delicado.'],abierto:['Código abierto','Sigue las guías del repositorio y mantiene cambios pequeños.']};
const NIVELES={inicial:'Estoy empezando',intermedio:'Ya programo',avanzado:'Tengo experiencia'};
const campo=(id,t,el)=>{el.id=id;return h('div',{className:'campo'},h('label',{htmlFor:id},t),el)};
function camposProyecto(c){const nivel=h('select',{onchange:e=>c.nivel=e.target.value},...Object.entries(NIVELES).map(([k,t])=>h('option',{value:k},t)));nivel.value=c.nivel;const caja=campo('p-nivel','Tu nivel, para ajustar las explicaciones',nivel);caja.hidden=!c.aprender;
  const modo=v=>{c.aprender=v==='si';caja.hidden=!c.aprender};
  return[h('fieldset',{},h('legend',{},'Qué tipo de proyecto es'),...Object.entries(FORMATOS).map(([k,[t,d]])=>opcion('formato',k,c.formato,t,d,v=>c.formato=v))),
    h('fieldset',{},h('legend',{},'Cómo quieres trabajar'),opcion('modo','no',c.aprender?'si':'no','Automático','El equipo trabaja y te resume el resultado.',modo),opcion('modo','si',c.aprender?'si':'no','Aprender mientras avanza','Un Tutor explica cada trabajo con diagramas, código comentado y una pregunta. Gasta más tokens y tarda un poco más.',modo),caja),
    campo('p-notas','Indicaciones para los agentes (opcional)',h('textarea',{value:c.notas,maxLength:4000,placeholder:'Por ejemplo: usamos Python 3.12 y los commits van en español',oninput:e=>c.notas=e.target.value}))]}
const base=()=>({formato:'propio',aprender:false,nivel:'inicial',notas:'',skills:{},carpetas:[],verificar:'',abrir:'',direccion:''});
const camposRevision=c=>[campo('p-verificar','Comando para comprobar cada cambio (opcional)',h('input',{value:c.verificar,maxLength:500,spellcheck:false,placeholder:'npm ci && npm test',oninput:e=>c.verificar=e.target.value})),h('p',{className:'nota'},'Si falla, el trabajo vuelve a quien programa. Corre en una copia limpia del proyecto, así que incluye la instalación de dependencias si hace falta. Tiene internet, pero no puede escribir en tus otras carpetas ni ver tus claves.'),
    campo('p-abrir','Comando que abre tu app web, para sacarle fotos (opcional)',h('input',{value:c.abrir,maxLength:500,spellcheck:false,placeholder:'npm ci && npm run dev',oninput:e=>c.abrir=e.target.value})),campo('p-direccion','Dirección donde se abre',h('input',{value:c.direccion,maxLength:500,spellcheck:false,placeholder:'http://localhost:5173',oninput:e=>c.direccion=e.target.value})),
      h('p',{className:'nota'},'Con ambos datos, tras cada cambio el Probador abre esa página en un navegador oculto, la fotografía como se ve en computador y celular, y devuelve el trabajo si algo quedó mal. Nunca fotografía tu pantalla. Las fotos se envían al modelo del Probador y gastan tokens. Necesita Chrome, Chromium, Brave o Edge.')];
function camposCarpetas(c){const lista=h('ul',{className:'carpetas'}),pinta=()=>lista.replaceChildren(...c.carpetas.map(d=>h('li',{},icono('carpeta'),h('span',{title:d},d),h('button',{type:'button',className:'icono','aria-label':'Quitar '+d,onclick:()=>{c.carpetas=c.carpetas.filter(x=>x!==d);pinta()}},icono('x')))));pinta();
  return[h('fieldset',{},h('legend',{},'Otras carpetas que el equipo puede leer'),lista,h('button',{type:'button',className:'borde',onclick:intentar(async()=>{const r=await invoke('elegir_carpeta',{titulo:'Carpeta que el equipo puede leer'});if(!r)return;const d=await invoke('compartible',{ruta:r});if(!c.carpetas.includes(d))c.carpetas=[...c.carpetas,d];pinta()})},'Agregar carpeta'),h('p',{className:'nota'},'Solo lectura. Sin esto, los agentes no deben usar archivos de fuera del proyecto.'))]}
function formatoProyecto(p){const nuevo=!ajustes.proyectos[p],c=structuredClone({...base(),...ajustes.proyectos[p]}),antes=JSON.stringify(c);
  pantalla(nuevo?null:{salir,sucia:()=>JSON.stringify(c)!==antes},h('h1',{},nombreDe(p)),h('p',{className:'tenue'},nuevo?'Cuéntale al equipo cómo es este proyecto. Puedes cambiarlo después.':'Se aplica desde el próximo mensaje.'),h('form',{onsubmit:intentar(async e=>{e.preventDefault();ajustes.proyectos[p]=c;await guardarAjustes();salir()})},...(nuevo?[...camposProyecto(c),...camposRevision(c),...camposCarpetas(c)]:[apartados('proyecto',[['Forma de trabajo',...camposProyecto(c)],['Revisión y fotos',...camposRevision(c)],['Carpetas',...camposCarpetas(c)]])]),h('div',{className:'acciones'},h('button',{className:'blanco'},nuevo?'Empezar':'Guardar'),nuevo?null:h('button',{type:'button',onclick:cerrarPantalla},'Cancelar'))))}

/* Skills */
const habilidades={};
const RECOMENDADAS={ponytail:['DietrichGebert/ponytail','El cambio más pequeño que resuelve todo el pedido, sin código de más.'],'diagnosing-bugs':['mattpocock/skills','Un método para encontrar la causa de un error antes de tocar código.'],tdd:['mattpocock/skills','Pruebas que valen la pena, escritas antes que el código.'],'codebase-design':['mattpocock/skills','Módulos simples por fuera, fáciles de probar y de cambiar.'],'frontend-design':['anthropics/skills','Interfaces con intención, que no parezcan plantilla.']};
const USOS={auto:'Cuando sirva',siempre:'Siempre',no:'Apagada'};
let filtroSkills='';
async function leerSkills(p=proyecto){if(!p)return;try{habilidades[p]=await invoke('skills_de',{proyecto:p});if(p===proyecto&&!$('cuerpo').hidden)contexto()}catch(e){console.error(e)}}
async function verSkills(p){filtroSkills='';const cuerpo=h('div',{className:'skills'}),cuenta=h('p',{className:'nota','aria-live':'polite'});
  const contar=()=>{const v=habilidades[p]||[],n=u=>v.filter(s=>s.uso===u).length;cuenta.textContent=`Activas: ${n('auto')} a elección del Director y ${n('siempre')} siempre.`};
  const fila=s=>{const uso=h('select',{'aria-label':'Uso de '+s.nombre,onchange:intentar(async e=>{const antes=s.uso,c=ajustes.proyectos[p]={...base(),...ajustes.proyectos[p]},previas=c.skills;c.skills={...previas,[s.nombre]:e.target.value};
        try{await guardarAjustes();avisoError.hidden=true;s.uso=uso.value;uso.dataset.uso=s.uso;contar()}catch(x){c.skills=previas;uso.value=antes;throw x}})},...Object.entries(USOS).map(([k,t])=>h('option',{value:k},t)));uso.value=s.uso;uso.dataset.uso=s.uso;
    return h('li',{},h('div',{},h('strong',{},s.nombre),h('span',{className:'tenue describe',title:s.descripcion},(!s.del_proyecto&&RECOMENDADAS[s.nombre]?.[1])||s.descripcion||'Sin descripción'),s.del_proyecto?null:h('span',{className:'nota'},s.origen)),uso)};
  const falta=([n,[repo,d]])=>h('li',{},h('div',{},h('strong',{},n),h('span',{className:'tenue'},d),h('span',{className:'orden'},'No la tienes. Para instalarla: ',h('code',{},`npx skills add ${repo} --skill ${n} -g`))));
  const grupo=(t,xs)=>xs.length?h('section',{},h('h2',{},t),h('ul',{className:'proveedores'},...xs)):null;
  const pinta=()=>{const v=habilidades[p]||[],q=filtroSkills.trim().toLowerCase(),ve=s=>!q||(s.nombre+' '+s.descripcion+' '+s.origen).toLowerCase().includes(q),r=s=>!s.del_proyecto&&s.nombre in RECOMENDADAS,x=v.filter(ve);
    masivos.forEach(m=>{m.boton.textContent=m.texto+(q?' estas':' todas');m.boton.disabled=!x.some(m.cambia)});vistas=x;
    const grupos=[grupo('De este proyecto',x.filter(s=>s.del_proyecto).map(fila)),grupo('Recomendadas',[...x.filter(r).map(fila),...Object.entries(RECOMENDADAS).filter(([n,[,d]])=>!v.some(s=>s.nombre===n)&&ve({nombre:n,descripcion:d,origen:''})).map(falta)]),grupo('Instaladas en tu equipo',x.filter(s=>!s.del_proyecto&&!r(s)).map(fila))].filter(Boolean);
    cuerpo.replaceChildren(...(grupos.length?grupos:[h('p',{className:'tenue'},'Ninguna skill coincide con tu búsqueda.')]));contar()};
  // Actúan sobre lo que se ve: con una búsqueda, solo sobre esos resultados.
  let vistas=[];const masivo=(texto,uso,cambia)=>({texto,cambia,boton:h('button',{type:'button',className:'borde',onclick:intentar(async()=>{const xs=vistas.filter(cambia),c=ajustes.proyectos[p]={...base(),...ajustes.proyectos[p]},previas=c.skills;c.skills={...previas,...Object.fromEntries(xs.map(s=>[s.nombre,uso]))};
    try{await guardarAjustes()}catch(e){c.skills=previas;throw e}avisoError.hidden=true;xs.forEach(s=>s.uso=uso);pinta()})})});
  const masivos=[masivo('Activar','auto',s=>s.uso==='no'),masivo('Apagar','no',s=>s.uso!=='no')];
  const vista=h('div',{},h('input',{type:'search',className:'buscar',placeholder:'Buscar skills','aria-label':'Buscar skills',oninput:e=>{filtroSkills=e.target.value;pinta()}}),cuerpo);
  pantalla({salir},h('h1',{},'Skills de '+nombreDe(p)),h('p',{className:'tenue'},'Son guías que le enseñan al equipo a hacer bien una tarea. En cada pedido, el Director revisa las activas y elige hasta tres que sirvan. También puedes pedir una escribiendo ',h('code',{},'/nombre'),' en el mensaje.'),h('div',{className:'acciones'},h('button',{className:'blanco',onclick:salir},'Listo'),...masivos.map(m=>m.boton)),cuenta,vista);
  pinta();await leerSkills(p);if(vista.isConnected&&!vista.contains(document.activeElement))pinta()}
let revisando=false;
// Copilot no dice si hay una sesión, y los modelos gratuitos de opencode envían el código a otros servicios: se conectan solo si la persona lo pide.
const AVISOS={copilot:'Necesita tu plan de Copilot y haber iniciado sesión con copilot login.',opencode:'Los modelos gratuitos envían tu código a sus proveedores, y algunos lo usan para mejorar el modelo.'};
let elegidosAhora=null;
const enAjustes=()=>!$('pantalla').hidden&&!!$('pantalla').querySelector('.proveedores')&&!$('pantalla').querySelector('.skills');
async function buscarModelos(solo){revisando=true;const partes=['claude','codex','gemini','opencode','copilot','abiertos'],antes=catalogo||[],previa=j=>antes.filter(p=>partes.indexOf(p.id)===j||j===partes.length-1&&!partes.includes(p.id)),v=partes.map((x,j)=>solo&&x!==solo?previa(j):null);
  await Promise.all(partes.map(async(parte,i)=>{if(v[i])return;try{v[i]=await invoke('catalogo',{parte})}catch(e){v[i]=[];error(e)}
    // Mientras falta una parte se mantiene lo que ya se sabía de ella.
    catalogo=v.flatMap((x,j)=>x||previa(j));
    if(v.every(Boolean))revisando=false;
    if(!ajustes.configurado&&elegidosAhora)v[i].forEach(p=>AVISOS[p.id]?0:p.falta?elegidosAhora.delete(p.id):antes.some(a=>a.id===p.id&&!a.falta)||elegidosAhora.add(p.id));
    if(enAjustes()&&!document.activeElement?.closest('.otro'))configuracion(elegidosAhora);else if(!$('cuerpo').hidden)panel()}));revisando=false}
let previos=null;
function configuracion(elegidos){if(!elegidos)previos=structuredClone(ajustes);const primera=!ajustes.configurado,pinta=()=>configuracion(elegidos);document.body.classList.toggle('primera',primera);
  if(!elegidos){elegidos=new Set(ajustes.proveedores);if(primera)catalogo?.forEach(p=>p.falta||AVISOS[p.id]||elegidos.add(p.id))}elegidosAhora=elegidos;
  const fila=p=>{const listo=!p.falta,on=elegidos.has(p.id);return h('li',{},h('div',{},h('strong',{},p.nombre),h('span',{className:'tenue'},listo?`Listo para usar, con ${p.modelos.length} ${p.modelos.length===1?'modelo':'modelos'}. ${!p.url?'':remoto(p)?'Tu código se envía a '+new URL(p.url).host+'.':'Funciona en tu equipo, sin límite de uso.'}${AVISOS[p.id]||''}`:p.falta),
      !p.entrar?null:p.url?h('span',{className:'orden'},'Prueba en una terminal con ',h('code',{},p.entrar),' y revisa de nuevo.'):h('span',{className:'orden'},'Ejecuta en una terminal ',h('code',{},p.entrar),' y revisa de nuevo.')),
    p.propio?h('button',{type:'button',className:'tenue',onclick:intentar(async()=>{await invoke('quitar_servidor',{id:p.id});elegidos.delete(p.id);catalogo=catalogo.filter(x=>x!==p);ajustes.proveedores=ajustes.proveedores.filter(x=>x!==p.id);if(!primera){reasignar();ordenarRelevos();await guardarAjustes();guardarRoles();previos=structuredClone(ajustes)}pinta()})},'Quitar'):null,
    listo||on?h('button',{type:'button',className:'borde','aria-pressed':on,'aria-label':(on?'Desconectar ':'Conectar ')+p.nombre,onclick:()=>{on?elegidos.delete(p.id):elegidos.add(p.id);pinta()}},on?[icono('ok'),'Conectado']:'Conectar'):null)};
  const util=catalogo?.some(p=>!p.falta&&elegidos.has(p.id));
  const igual=(a,b)=>JSON.stringify(a)===JSON.stringify(b),revisar=h('button',{type:'button',className:primera?'':'borde',disabled:revisando,onclick:()=>{buscarModelos();pinta()}},revisando?'Revisando':'Revisar de nuevo');
  const modelos=[h('p',{className:'tenue'},'NexoADE usa los programas que ya tienes instalados, con tu propia sesión. También puedes sumar modelos abiertos.'),h('ul',{className:'proveedores'},...(catalogo||[]).map(fila),revisando?h('li',{className:'tenue'},'Buscando modelos en tu equipo'):null),otroServidor(id=>{elegidos.add(id);pinta()})];
  pantalla(primera?null:{salir:()=>{ajustes={...previos,proveedores:ajustes.proveedores};salir()},sucia:()=>!igual(ajustes,previos)||!igual([...elegidos].sort(),[...ajustes.proveedores].sort())},h('h1',{},primera?'Conecta tus modelos':'Ajustes'),
    ...(primera?modelos:[apartados('ajustes',[['Modelos',...modelos,h('div',{className:'acciones'},revisar)],['Sin tokens',relevos(elegidos)],['Actualizaciones',avisosVersion()]])]),
    h('div',{className:'acciones'},h('button',{className:'blanco',disabled:!util,onclick:intentar(async()=>{ajustes={...ajustes,configurado:true,proveedores:[...elegidos]};reasignar();ordenarRelevos();await guardarAjustes();await invoke('guardar_roles',{roles});document.body.classList.remove('primera');if(primera)inicio();else salir()})},primera?'Continuar':'Guardar'),
      primera?revisar:h('button',{onclick:cerrarPantalla},'Cancelar')),
    !revisando&&!util?h('p',{className:'nota'},'Conecta al menos uno para continuar.'):null)}
// Nadie queda con un modelo que se acaba de desconectar.
function reasignar(){const p=conectados().find(p=>p.modelos.length);if(!p)return;const m=p.modelos.find(m=>m.id==='claude-sonnet-5-6')||p.modelos[0];for(const r of roles)if(!ajustes.proveedores.includes(r.motor)){
    // El Consultor solo cambia a un modelo que sepa buscar. Si no hay, conserva el suyo y queda sin participar.
    const q=r.tipo!=='consultor'?p:conectados().find(p=>p.modelos.length&&sabeBuscar(p.id));if(!q)continue;const n=q===p?m:q.modelos[0];Object.assign(r,{motor:q.id,modelo:n.id,esfuerzo:n.normal})}}
function nuevaIdea(){const c=base(),d={padre:pref('padre')||'',nombre:'',idea:''},lugar=h('span',{className:'tenue'},d.padre||'Aún no eliges un lugar'),b=h('button',{className:'blanco'},'Empezar entrevista');
  const elegir=intentar(async()=>{const p=await invoke('elegir_carpeta',{titulo:'Dónde crear el proyecto'});if(p){d.padre=p;pref('padre',p);lugar.textContent=p}});
  pantalla({salir,sucia:()=>!!(d.idea.trim()||d.nombre.trim())},h('h1',{},'Crear desde una idea'),h('p',{className:'tenue'},'El Director te hará preguntas y cuestionará la idea hasta tener un plan claro. No se programa nada hasta que lo apruebes.'),
    h('form',{onsubmit:intentar(async e=>{e.preventDefault();if(b.disabled)return;if(!d.padre)throw'Elige dónde crear la carpeta del proyecto.';b.disabled=true;
      try{const p=await invoke('crear_proyecto',d);ajustes.proyectos[p]=c;if(!proyectos.includes(p))proyectos.push(p);await guardarAjustes();ideas[p]=true;borradores[p+'|']=d.idea;irA(p,null);await $('componer').onsubmit(new Event('submit'))}finally{b.disabled=false}})},
      campo('i-idea','Tu idea',h('textarea',{required:true,placeholder:'Qué quieres crear, para quién y qué problema resuelve. Da lo mismo si aún está desordenado.',oninput:e=>d.idea=e.target.value})),
      campo('i-nombre','Nombre de la carpeta',h('input',{required:true,maxLength:60,placeholder:'mi-proyecto',spellcheck:false,oninput:e=>d.nombre=e.target.value})),
      h('div',{className:'lugar'},h('button',{type:'button',className:'borde',onclick:elegir},'Elegir lugar'),lugar),...camposProyecto(c),
      h('div',{className:'acciones'},b,h('button',{type:'button',onclick:cerrarPantalla},'Cancelar'))));$('i-idea').focus()}
function menuAbrir(ancla){const ir=f=>()=>{$('menu').hidePopover();f()};abrirMenu(ancla,'',[h('button',{className:'rama',title:'Ctrl+T',onclick:ir(abrir)},icono('carpeta'),h('span',{},'Abrir una carpeta')),h('button',{className:'rama',onclick:ir(nuevaIdea)},icono('idea'),h('span',{},'Crear desde una idea'))])}

function componer(){const m=chat(),viva=m?.estado==='viva';$('componer').hidden=!proyecto;const b=$('enviar');b.replaceChildren(icono(viva?'parar':'subir'));b.setAttribute('aria-label',viva?'Detener':'Enviar');b.title=viva?'Detener al equipo':'Enviar (Enter)';
  $('texto').placeholder=(m?m.entrevista:ideas[proyecto])?'Responde o cuéntame más de tu idea':'Pregunta algo o pide un cambio';const on=enEquipo();$('equipo').replaceChildren(h('span',{className:'puntos'},...on.map(r=>h('span',{className:'punto',c:r.color}))),`Equipo de ${on.length}`);
  const e=$('entrega');e.hidden=!m||viva||!m.hay_cambios&&!publicable(m);if(!e.hidden&&!m.hay_cambios)e.replaceChildren(...entregaPr(m));else if(!e.hidden){leerDiff(m);const d=diffs[m.id],id=m.id,q='tirar'+id,listo=m.estado==='espera'&&!m.observaciones;
    e.replaceChildren(h('span',{},m.observaciones?'Cambios con observaciones':listo?'Cambios listos':'Cambios sin terminar'),d?.texto!=null?h('span',{className:'tenue'},`${d.archivos} ${d.archivos===1?'archivo':'archivos'} `,h('span',{className:'suma'},'+'+d.mas),' ',h('span',{className:'resta'},'−'+d.menos)):null,h('span',{className:'hueco'}),
      h('button',{onclick:()=>{mostrar('cambios')}},'Ver'),h('button',{className:'peligro',onclick:intentar(async()=>{if(confirmar!==q){confirmar=q;return componer()}confirmar=null;await invoke('descartar',{id});sinGuardarEn(m.worktree).forEach(([cl])=>anotarEdicion(cl))})},confirmar===q?'Sí, descartar':'Descartar'),
      h('button',{className:listo?'blanco':'borde',title:'Crea un commit en una rama aparte',onclick:intentar(()=>{const x=sinGuardarEn(m.worktree)[0];if(x)throw`Primero guarda o descarta lo que editaste en ${x[1].ruta}.`;return invoke('guardar',{id})})},listo?'Guardar en rama':'Guardar igual'))}
  contexto()}
async function leerRepo(p=proyecto){if(!p)return;try{repos[p]=await invoke('repo',{proyecto:p});if(p===proyecto)componer()}catch(e){console.error(e)}}
addEventListener('focus',()=>{leerRepo();leerSkills()});
function contexto(){const r=repos[proyecto];$('contexto').replaceChildren(...(proyecto?[h('span',{title:proyecto},icono('carpeta'),nombreDe(proyecto)),r===undefined?null:!r?h('span',{},icono('rama'),'Sin Git: solo conversación'):h('button',{type:'button',title:'Cambiar de rama','aria-haspopup':'true',onclick:e=>menuRamas(e.currentTarget)},icono('rama'),h('span',{},r.actual||'Sin rama')),r?.sin_commit?h('span',{title:'Archivos modificados en tu carpeta que aún no tienen commit'},`${r.sin_commit} sin commit`):null,r?.delante?h('span',{title:'Commits que aún no subes'},`↑ ${r.delante}`):null,r?.detras?h('span',{title:'Commits remotos que aún no traes'},`↓ ${r.detras}`):null,h('button',{type:'button',title:'Abrir una terminal en la carpeta del proyecto','aria-label':'Abrir una terminal en la carpeta del proyecto',onclick:()=>abrirTerminal(false)},icono('terminal'),h('span',{},'Terminal')),h('span',{className:'hueco'}),h('button',{type:'button',title:'Skills que el equipo puede usar en este proyecto',onclick:()=>verSkills(proyecto)},icono('skill'),h('span',{},(n=>n?`${n} ${n===1?'skill':'skills'}`:'Skills')((habilidades[proyecto]||[]).filter(s=>s.uso!=='no').length))),h('button',{type:'button',title:'Cambiar el tipo de proyecto y el modo',onclick:()=>formatoProyecto(proyecto)},h('span',{},(c=>FORMATOS[c.formato][0]+(c.aprender?', aprendiendo':', automático'))(ajustes.proyectos[proyecto]||base())))].filter(Boolean):[h('div',{className:'inicio'},h('button',{className:'blanco',onclick:abrir},'Abrir una carpeta'),h('button',{className:'borde',onclick:nuevaIdea},'Crear desde una idea'))]))}

/* Panel dividido */
// Se vuelve a leer con cada acción del equipo, de a una lectura por vez, para ver los cambios mientras ocurren.
const claveDiff=m=>[m.estado,m.mensajes.length,m.notas.filter(n=>n.fin!=null).length,m.hay_cambios,m.worktree,m.acciones.length].join();
async function leerDiff(m){const k=claveDiff(m),v=diffs[m.id];if(v?.k===k||v?.leyendo)return;diffs[m.id]={...v,leyendo:true};const d={k};
  try{d.texto=await invoke('cambios',{id:m.id});d.por=porArchivo(d.texto);d.archivos=d.por.size;d.mas=d.menos=0;for(const a of d.por.values()){d.mas+=a.mas;d.menos+=a.menos}}catch(e){d.error=String(e)}
  const igual=d.texto===v?.texto&&!d.error;diffs[m.id]=d;const x=chat();if(x?.id!==m.id)return;componer();cabezas();if(seVe('cambios')&&!igual)panel();if(seVe('archivos'))recargarArchivos();if(claveDiff(x)!==k&&(seVe('cambios')||seVe('archivos')))setTimeout(()=>chat()===x&&leerDiff(x),500)}
// Ruta, tipo de cambio y líneas nuevas de cada archivo de un diff.
function porArchivo(t){const r=new Map;for(const b of t.split(/^(?=diff --git )/m)){if(!b.startsWith('diff --git '))continue;const ls=b.trimEnd().split('\n'),i=ls.findIndex(l=>l.startsWith('@@')),cab=ls.slice(0,i<0?undefined:i),q=(p)=>cab.find(l=>l.startsWith(p))?.slice(p.length).replace(/\t$/,'');
    const ruta=q('+++ b/')??q('--- a/')??(ls[0].match(/ b\/(.*)$/)||[,ls[0]])[1],a={tipo:cab.some(l=>l.startsWith('new file'))?'nuevo':cab.some(l=>l.startsWith('deleted file'))?'borrado':'cambiado',lineas:i<0?['Sin contenido de texto']:ls.slice(i),nuevas:new Set,mas:0,menos:0};let n=0;
    if(i>=0)for(const l of a.lineas){const h=l.match(/^@@ -\S+ \+(\d+)/);if(h)n=+h[1];else if(l[0]==='+'){a.nuevas.add(n++);a.mas++}else if(l[0]==='-')a.menos++;else if(l[0]===' ')n++}
    r.set(ruta,a)}return r}
const lineasDiff=c=>h('div',{className:'codigo'},...c.slice(0,1500).map(l=>h('div',{className:l[0]==='+'?'mas':l[0]==='-'?'menos':l[0]==='@'?'tenue':''},l||' ')),c.length>1500?h('div',{className:'tenue'},`Hay ${c.length-1500} líneas más`):null);
const TIPOS={nuevo:'Nuevo',borrado:'Borrado',cambiado:'Modificado'};
function verDiff(m){leerDiff(m);const d=diffs[m.id];if(d.error)return h('p',{className:'nada'},d.error);if(d.texto==null)return h('p',{className:'nada'},'Leyendo cambios');if(!d.texto.trim())return h('p',{className:'nada'},m.estado==='viva'?'El equipo aún no cambia archivos. Aparecerán aquí a medida que los edite.':'No hay cambios sin guardar en este chat.');
  return h('div',{id:'diff',className:'diff'},...verArchivos(d.por,true))}
function verArchivos(por,locales){return[...por].map(([ruta,a])=>h('div',{},h('h3',{},locales?h('button',{title:a.tipo==='borrado'?TIPOS.borrado:'Ver el archivo',disabled:a.tipo==='borrado',onclick:()=>mostrarArchivo(ruta)},iconoArchivo(ruta),ruta):h('span',{className:'ruta-diff'},iconoArchivo(ruta),ruta),h('span',{className:'tenue'},TIPOS[a.tipo]+' ',h('span',{className:'suma'},'+'+a.mas),' ',h('span',{className:'resta'},'−'+a.menos))),lineasDiff(a.lineas)))}

/* Archivos */
const E={k:null,abiertas:new Set,hijos:new Map,sel:null,ed:null,error:null,modo:'contenido'},expl=h('div',{id:'explorador'});
const donde=()=>({id:chat()?.id??null,proyecto});
const cambiosDe=()=>diffs[chat()?.id]?.por||new Map;
async function abrirCarpeta(ruta){const k=E.k;try{const v=await invoke('carpeta',{...donde(),ruta});if(k===E.k)E.hijos.set(ruta,v)}catch(e){if(k===E.k){E.hijos.delete(ruta);E.abiertas.delete(ruta);if(!ruta)E.error=String(e)}}}
const enVisor=()=>E.sel&&visual(E.sel)&&E.modo!=='texto';
function soltarDoc(){E.doc?.soltar();E.doc=null}
async function leerArchivo(){const k=E.k,ruta=E.sel;if(!ruta)return soltarDoc();
  if(enVisor()){const vale=()=>k===E.k&&ruta===E.sel&&enVisor();let marca;try{const d=donde();marca=k+'|'+ruta+'|'+await invoke('huella',{...d,ruta});if(!vale()||E.doc?.marca===marca)return;const doc=await verDocumento(ruta,await invoke('leer_bytes',{...d,ruta}));if(!vale()||E.doc?.marca===marca)return doc.soltar();soltarDoc();E.doc={...doc,ruta,marca};E.error=null}catch(e){if(vale()){soltarDoc();E.error=String(e?.message||e)}}return}
  soltarDoc();const cl=k+'|'+ruta,d=donde(),vale=()=>k===E.k&&ruta===E.sel&&!enVisor();
  try{const ed=E.ed?.clave===cl?E.ed:null;if(ed){if(ed.guardando)return;const hu=await invoke('huella',{...d,ruta});if(!vale()||E.ed!==ed||ed.guardando)return;if(hu===(ediciones.get(cl)||ed).huella){E.error=null;return}}
    let t;try{t=await invoke('abrir_texto',{...d,ruta});if(!t.utf8&&tambienTexto(ruta))t.texto=decodificar(new Uint8Array(await invoke('leer_bytes',{...d,ruta})))}catch(e){if(!tambienTexto(ruta))throw e;t={texto:decodificar(new Uint8Array(await invoke('leer_bytes',{...d,ruta}))).slice(0,1e6),huella:'',fijo:'Es muy grande para editarlo aquí.'}}
    if(!vale()||E.ed?.guardando)return;abrirEditor(cl,ruta,d,t);E.error=null}
  catch(e){if(!vale())return;const ed=E.ed;if(ed?.clave===cl&&ediciones.has(cl))ed.avisar(String(e?.message||e));else E.error=String(e?.message||e)}}
// Lo que se edita y aún no se guarda se conserva al cambiar de archivo, de chat o de proyecto.
const ediciones=new Map;
function anotarEdicion(cl,x){x?ediciones.set(cl,x):ediciones.delete(cl);invoke('editados',{n:ediciones.size});expl.querySelectorAll('[data-ruta]').forEach(b=>b.classList.toggle('sucio',ediciones.has(E.k+'|'+b.dataset.ruta)))}
function abrirEditor(cl,ruta,d,t){const ls=t.texto.split('\n');if(ls.length>MAX_LINEAS){t.texto=ls.slice(0,MAX_LINEAS).join('\n');t.fijo=`Es muy largo para editarlo aquí. Se ven las primeras ${MAX_LINEAS} líneas de ${ls.length}.`}
  let ed=E.ed?.clave===cl?E.ed:null,x=ediciones.get(cl);
  if(!ed){const acciones=h('div',{className:'acciones-editor',hidden:true},h('button',{type:'button',onclick:()=>descartarEdicion(cl)},'Descartar'),h('button',{type:'button',className:'blanco',title:'Guardar (Ctrl+S)',onclick:intentar(()=>guardarEdicion(cl))},'Guardar'));
    const copia=k=>k.slice(k.indexOf('|')+1)||null;
    ed=E.ed=Object.assign(crearEditor(ruta,t.texto,{cambio(s){acciones.hidden=!s;const y=ediciones.get(cl);if(!s)return anotarEdicion(cl);if(y)y.texto=ed.texto;else anotarEdicion(cl,{ruta,d,copia:copia(E.k),texto:ed.texto,original:ed.base,huella:ed.huella})}}),{clave:cl,acciones});
    ed.base=t.texto;ed.huella=t.huella;ed.motivo=t.fijo;if(x){ed.cargar(x.texto,x.original);acciones.hidden=false}else return}
  ed.motivo=t.fijo;
  if(x&&t.huella!==x.huella){if(t.texto===x.original){x.huella=ed.huella=t.huella;return}return choque(cl,t)}
  if(!x){ed.base=t.texto;ed.huella=t.huella;ed.avisar('');ed.cargar(t.texto)}}
function choque(cl,t){const ed=E.ed;if(ed?.clave!==cl)return;ed.avisar('Este archivo cambió mientras lo editabas.',['Guardar mi versión',intentar(()=>guardarEdicion(cl,true))],['Usar la nueva',()=>{anotarEdicion(cl);ed.acciones.hidden=true;ed.base=t.texto;ed.huella=t.huella;ed.avisar('');ed.cargar(t.texto)}])}
async function guardarEdicion(cl,forzar=false){const x=ediciones.get(cl),ed=E.ed?.clave===cl?E.ed:null;if(!x||x.guardando)return;x.guardando=true;if(ed)ed.guardando=true;const texto=x.texto;
  try{const huella=await invoke('guardar_texto',{...x.d,copia:x.copia,ruta:x.ruta,texto,huella:forzar?null:x.huella});Object.assign(x,{huella,original:texto});const y=E.ed?.clave===cl?E.ed:null;if(y){y.base=texto;y.huella=huella;y.avisar('');y.guardado(texto)}if(x.texto===texto)anotarEdicion(cl)}
  catch(e){if(ed&&String(e).startsWith('El archivo cambió')){const t=await invoke('abrir_texto',{...x.d,ruta:x.ruta});return choque(cl,t)}throw e}
  finally{x.guardando=false;if(ed)ed.guardando=false}
  leerRepo(x.d.proyecto);const m=chat();if(x.copia&&m?.worktree===x.copia){delete diffs[m.id];leerDiff(m)}}
function descartarEdicion(cl){const x=ediciones.get(cl),ed=E.ed;anotarEdicion(cl);if(ed?.clave!==cl||!x)return;ed.avisar('');ed.cargar(x.original);ed.acciones.hidden=true;ed.area.focus();leerArchivo()}
// La copia del equipo solo se edita cuando nadie más está trabajando en ella.
function permisoEditor(){const m=chat();E.ed?.fijar(E.ed.motivo||(m?.worktree&&m.estado==='viva'?'El equipo está trabajando en esta copia.':''))}
const sinGuardarEn=copia=>[...ediciones].filter(([,x])=>x.copia===copia);
listen('cerrar',()=>{const xs=[...ediciones],d=$('salida'),cerrar=()=>d.close();if(d.open||!xs.length)return xs.length?null:invoke('salir');const falla=h('p',{className:'peligro',role:'alert',hidden:true});
  d.replaceChildren(h('h2',{id:'salida-titulo'},xs.length===1?'Hay un archivo sin guardar':`Hay ${xs.length} archivos sin guardar`),h('ul',{},...xs.map(([,x])=>h('li',{},iconoArchivo(x.ruta),h('span',{title:x.ruta},x.ruta),h('span',{className:'tenue'},nombreDe(x.d.proyecto))))),falla,
    h('div',{className:'acciones'},h('button',{className:'blanco',onclick:async()=>{for(const[cl]of xs)try{await guardarEdicion(cl)}catch(e){falla.textContent=String(e);falla.hidden=false;return}if(!ediciones.size)invoke('salir');else{falla.textContent='Un archivo cambió mientras lo editabas. Cancela y ábrelo para elegir qué versión guardar.';falla.hidden=false}}},'Guardar y salir'),h('button',{className:'peligro',onclick:()=>invoke('salir')},'Salir sin guardar'),h('span',{className:'hueco'}),h('button',{onclick:cerrar},'Cancelar')));d.showModal()});
async function recargarArchivos(){await Promise.all(['',...E.abiertas].map(abrirCarpeta).concat(leerArchivo()));if(seVe('archivos'))pintarArchivos()}
async function mostrarArchivo(ruta,modo='contenido'){prepararArchivos();const p=ruta.split('/').slice(0,-1);p.forEach((_,i)=>E.abiertas.add(p.slice(0,i+1).join('/')));Object.assign(E,{sel:ruta,error:null,modo});mostrar('archivos');await recargarArchivos();expl.querySelector('.fila-arbol[aria-current=true]')?.scrollIntoView({block:'nearest'})}
// Al pasar de tu carpeta a la copia del equipo se conservan las carpetas abiertas y el archivo elegido.
function prepararArchivos(){const m=chat(),k=proyecto+'|'+(m?.worktree||'');if(E.k===k)return false;if(!E.k?.startsWith(proyecto+'|')){E.abiertas.clear();E.sel=null}E.k=k;E.error=null;E.hijos.clear();return true}
// En la capa superior ocupa toda la ventana sin mover el documento, así un PDF no se recarga.
function ampliar(v){if(v.matches('[popover]'))return v.hidePopover();v.popover='auto';v.ontoggle=e=>{if(e.newState==='closed'&&v.isConnected)v.removeAttribute('popover')};v.showPopover()}
const migas=r=>{const p=r.split('/'),n=p.pop();return[p.length?h('span',{className:'tenue'},p.join('/')+'/'):null,n].filter(Boolean)};
function pintarArchivos(){const amplio=!!expl.querySelector('.visor[popover]');const m=chat(),cs=cambiosDe(),ar=expl.querySelector('.arbol')?.scrollTop||0,vi=expl.querySelector('.visor .codigo'),pos=[vi?.scrollTop||0,vi?.scrollLeft||0],mismo=expl.dataset.sel===E.sel+E.modo,tocadas=new Set([...cs.keys()].flatMap(r=>r.split('/').slice(0,-1).map((_,i,p)=>p.slice(0,i+1).join('/'))));
  const foco=document.activeElement?.dataset?.ruta;
  const rama=(ruta,n)=>(E.hijos.get(ruta)||[]).flatMap(e=>{const r=ruta?ruta+'/'+e.nombre:e.nombre,ab=E.abiertas.has(r),c=cs.get(r);
    return[h('button',{className:'fila-arbol'+(c?' '+c.tipo:'')+(ediciones.has(E.k+'|'+r)?' sucio':''),'data-ruta':r,title:c?`${r}: ${TIPOS[c.tipo].toLowerCase()}`:r,style:`--n:${n}`,...(e.carpeta?{'aria-expanded':ab}:{'aria-current':r===E.sel}),onclick:async()=>{if(!e.carpeta){Object.assign(E,{sel:r,error:null,modo:'contenido'});await leerArchivo()}else if(ab)E.abiertas.delete(r);else{E.abiertas.add(r);await abrirCarpeta(r)}pintarArchivos()}},e.carpeta?icono(ab?'abajo':'lateral'):h('span',{className:'sin-flecha'}),e.carpeta?iconoCarpeta(e.nombre,ab):iconoArchivo(e.nombre),h('span',{className:'nombre'},e.nombre),c||e.carpeta&&tocadas.has(r)?h('span',{className:'punto',c:c?.tipo==='nuevo'?'verde':'ambar'}):null),...(e.carpeta&&ab?rama(r,n+1):[])]});
  const c=cs.get(E.sel),ver=c&&(E.modo==='cambios'||c.tipo==='borrado'),ed=!ver&&!enVisor()&&!E.error&&E.ed?.clave===E.k+'|'+E.sel?E.ed:null;if(ed){ed.lineasNuevas(c?.nuevas);permisoEditor()}
  const doc=ed?ed.el:!ver&&enVisor()&&E.doc?.ruta===E.sel?E.doc.el:null,fijo=doc&&mismo&&expl.dataset.cambio===String(c?.tipo)&&expl.contains(doc);
  const visor=fijo?null:E.sel?h('section',{className:'visor','aria-label':'Contenido de '+E.sel},h('header',{},iconoArchivo(E.sel),h('strong',{title:E.sel},...migas(E.sel)),ed?.acciones,c?h('div',{className:'vistas mini'},...[['contenido','Contenido'],['cambios','Cambios']].map(([k,t])=>h('button',{'aria-pressed':(ver?'cambios':'contenido')===k,onclick:async()=>{E.modo=k;await leerArchivo();pintarArchivos()}},t))):null,
      !ver&&tambienTexto(E.sel)?h('button',{className:'como',onclick:async()=>{Object.assign(E,{modo:E.modo==='texto'?'contenido':'texto',error:null});await leerArchivo();pintarArchivos()}},E.modo==='texto'?'Ver archivo':'Ver texto'):null,
      documentoExterno(E.sel)&&c?.tipo!=='borrado'?h('button',{className:'icono',title:'Abrir con otro programa','aria-label':'Abrir con otro programa',onclick:intentar(()=>invoke('abrir_fuera',{...donde(),ruta:E.sel}))},icono('afuera')):null,h('button',{className:'icono',title:'Ampliar o volver al panel (Esc)','aria-label':'Ampliar archivo',onclick:e=>ampliar(e.currentTarget.closest('.visor'))},icono('ampliar')),h('button',{className:'cerrar','aria-label':'Cerrar archivo',onclick:()=>{E.sel=null;soltarDoc();pintarArchivos()}},icono('x'))),
    ver?lineasDiff(c.lineas):E.error?h('p',{className:'nada'},E.error):doc?doc:h('p',{className:'nada'},'Leyendo')):null;
  expl.dataset.sel=E.sel+E.modo;expl.dataset.cambio=String(c?.tipo);
  const partes=[h('div',{className:'lugar-arbol'},h('span',{title:m?.worktree||proyecto},m?.worktree?'Copia del equipo, con cambios sin guardar':'Tu carpeta'),h('button',{title:'Abrir una terminal en esta carpeta',onclick:()=>abrirTerminal(true)},icono('terminal'),'Terminal')),h('nav',{className:'arbol','aria-label':'Archivos'},...(E.hijos.has('')?rama('',0):[h('p',{className:'nada'},E.error||'Leyendo')]))];
  const antes=ed&&{x:ed.marco.scrollLeft,y:ed.marco.scrollTop,foco:document.activeElement===ed.area};
  // Mover un PDF de lugar lo recarga: si es el mismo documento, solo se renueva lo demás.
  if(fijo){expl.querySelector('.lugar-arbol').replaceWith(partes[0]);expl.querySelector('.arbol').replaceWith(partes[1])}else {expl.replaceChildren(partes[0],h('div',{className:'reparto'+(E.sel?' con-visor':'')},partes[1],visor));if(amplio&&visor)ampliar(visor);if(ed){if(antes.foco)ed.area.focus({preventScroll:true});ed.marco.scrollLeft=antes.x;ed.marco.scrollTop=antes.y}}
  expl.querySelector('.arbol').scrollTop=ar;const nv=expl.querySelector('.visor .codigo');if(nv&&mismo){nv.scrollTop=pos[0];nv.scrollLeft=pos[1]}
  if(foco)[...expl.querySelectorAll('[data-ruta]')].find(b=>b.dataset.ruta===foco)?.focus({preventScroll:true})}
const abrirTerminal=intentar(copia=>invoke('terminal',{id:copia?chat()?.id??null:null,proyecto}));
let explVisto=false;
function panel(){const m=chat();cabezas();if(m?.worktree)leerDiff(m);panelArchivos();if(seVe('cambios')){const top=$('diff')?.scrollTop;$('p-cambios').replaceChildren(m?verDiff(m):h('p',{className:'nada'},'Aquí verás el código que cambie el equipo.'));if(top&&$('diff'))$('diff').scrollTop=top}if(seVe('agentes'))panelAgentes(m);panelPRs()}
// El explorador se conserva entre avisos del equipo, para no perder el desplazamiento ni el foco.
function panelArchivos(){if(!seVe('archivos')){explVisto=false;return}const otra=prepararArchivos();permisoEditor();if(!explVisto){explVisto=true;if(!expl.isConnected)$('p-archivos').append(expl);pintarArchivos();recargarArchivos()}else if(otra)recargarArchivos()}
// El mensaje completo ya está en el chat.
function resumen(t){const l=t.split('\n').map(l=>l.replace(/^\s*(#{1,6}|[-*]|\d+[.)])\s+/,'').trim()).find(l=>l&&!/^(-{3,}|```.*)$/.test(l))||'';return l.length>140?l.slice(0,140).trimEnd()+'…':l}
function panelAgentes(m){const p=$('p-agentes');
  const pos=new Map([...p.querySelectorAll('.registro')].map(e=>[e.dataset.rol,e.scrollHeight-e.scrollTop-e.clientHeight<40?-1:e.scrollTop]));
  const cuerpo=h('div',{id:'agentes'},...(m?m.roles.filter(r=>r.activo||m.notas.some(n=>n.rol===r.id)):enEquipo()).map(r=>{
    const ns=m?m.notas.filter(n=>n.rol===r.id):[],n=ns.at(-1),viva=n&&n.fin==null,k=m?.id+r.id,ab=ns.length>0&&!plegado[k];
    const xs=ab?[...ns.map(n=>[n.inicio,n.texto,1]),...m.acciones.filter(a=>a.rol===r.id&&!m.mensajes.some(s=>s.rol===r.id&&s.texto.trim()===a.texto.trim())).map(a=>[a.t,a.texto]),...(['editor','junior'].includes(r.tipo)?[]:m.mensajes.filter(s=>s.rol===r.id).map(s=>[s.t,resumen(s.texto)]))].sort((a,b)=>a[0]-b[0]).slice(-250):[];
    return h('section',{className:'agente'+(ab?' abierto':'')+(viva?' vivo':''),c:r.color},h('button',{'aria-expanded':ab,disabled:!ns.length,'data-agente':r.id},h('span',{className:'punto'+(viva?' late':'')}),r.nombre,h('span',{className:'tenue'},nombreModelo(r)),h('span',{className:'estado','data-vivo':viva?n.inicio:''},viva?reloj(ahora(m)-n.inicio):n?'Terminó':'En espera')),
      ab?h('ul',{className:'registro','data-rol':r.id},...xs.map(([,t,f])=>h('li',{className:f?'fase':''},linea(t)))):null)}));
  p.replaceChildren(cuerpo);
  p.querySelectorAll('.registro').forEach(e=>{const s=pos.get(e.dataset.rol)??-1;e.scrollTop=s<0?e.scrollHeight:s})}
// El panel se redibuja con cada acción: escuchar en el contenedor evita perder un clic a medias.
const plegar=e=>{const id=e.target.closest('[data-agente]:not(:disabled)')?.dataset.agente;if(!id||e.type==='keydown'&&e.key!=='Enter'&&e.key!==' ')return;if(e.type==='keydown')e.preventDefault();const k=chat().id+id;plegado[k]=!plegado[k];panel();if(e.type==='keydown')$('p-agentes').querySelector(`[data-agente="${id}"]`)?.focus()};
$('p-agentes').onpointerdown=$('p-agentes').onkeydown=plegar;
addEventListener('focus',()=>{if(proyecto&&seVe('archivos'))recargarArchivos()});
setInterval(()=>{const m=chat();if(m?.estado==='viva')document.querySelectorAll('#p-agentes [data-vivo]').forEach(e=>{if(e.dataset.vivo!=='')e.textContent=reloj(ahora(m)-e.dataset.vivo)})},1000);

/* Menús */
function abrirMenu(ancla,clase,hijos){const m=$('menu');m.className=clase;m.replaceChildren(...hijos);if(!m.matches(':popover-open'))m.showPopover();
  const a=ancla.getBoundingClientRect();m.style.left=Math.max(12,Math.min(a.left,innerWidth-m.offsetWidth-12))+'px';const abajo=a.top<innerHeight/2;m.style.top=abajo?a.bottom+8+'px':'auto';m.style.bottom=abajo?'auto':innerHeight-a.top+8+'px'}
function menuRamas(ancla){const p=proyecto,lista=h('div',{}),filtro=h('input',{className:'filtro',placeholder:'Buscar o crear una rama','aria-label':'Buscar o crear una rama',spellcheck:false});let primera;
  const ir=(rama,crear)=>intentar(async()=>{$('menu').hidePopover();await invoke('cambiar_rama',{proyecto:p,rama,crear});await leerRepo(p)})();
  const pintar=()=>{const r=repos[p],q=filtro.value.trim();if(!r)return;const xs=r.ramas.filter(x=>x.nombre.toLowerCase().includes(q.toLowerCase())),existe=r.ramas.some(x=>x.nombre===q);primera=existe?()=>ir(q,false):q&&!xs.length?()=>ir(q,true):xs.length===1&&!xs[0].ocupada?()=>ir(xs[0].nombre,false):null;
    lista.replaceChildren(...xs.slice(0,80).map(x=>{const aqui=x.nombre===r.actual;return h('button',{className:'rama',disabled:x.ocupada||aqui,title:x.nombre,onclick:()=>ir(x.nombre,false)},icono(aqui?'ok':'rama'),h('span',{},x.nombre),aqui?h('small',{},'Estás aquí'):x.ocupada?h('small',{},'La usa un chat'):x.remota?h('small',{},'Remota'):null)}),
      ...(q&&!existe?[h('button',{className:'rama',onclick:()=>ir(q,true)},icono('mas'),h('span',{},`Crear rama ${q}`))]:[]))};
  filtro.oninput=pintar;filtro.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();primera?.()}};pintar();abrirMenu(ancla,'ramas',[filtro,lista]);filtro.focus();leerRepo(p).then(pintar)}

/* Modelos */
const proveedor=r=>catalogo?.find(p=>p.id===r.motor),modelo=r=>proveedor(r)?.modelos.find(m=>m.id===r.modelo);
const nombreModelo=r=>(modelo(r)?.nombre||r.modelo)+(r.esfuerzo?' '+(ESFUERZOS[r.esfuerzo]||r.esfuerzo).toLowerCase():'');
function selectores(r,alCambiar){const cambiar=f=>e=>{f(e.target.value);guardarRoles();alCambiar()};
  const m=h('select',{'aria-label':'Modelo de '+r.nombre,onchange:cambiar(v=>{const[motor,...id]=v.split('|');r.motor=motor;r.modelo=id.join('|');const n=modelo(r);if(!n.esfuerzos.includes(r.esfuerzo))r.esfuerzo=n.normal})},
    ...(modelo(r)&&ajustes.proveedores.includes(r.motor)?[]:[h('option',{value:r.motor+'|'+r.modelo},r.modelo+(revisando||!catalogo?'':' (no disponible)'))]),...conectados().filter(p=>p.modelos.length&&(r.tipo!=='consultor'||sabeBuscar(p.id))).map(p=>h('optgroup',{label:p.nombre},...p.modelos.map(x=>h('option',{value:p.id+'|'+x.id},x.nombre)))));m.value=r.motor+'|'+r.modelo;
  const xs=modelo(r)?.esfuerzos||(r.esfuerzo?[r.esfuerzo]:[]),e=h('select',{'aria-label':'Esfuerzo de '+r.nombre,disabled:!xs.length,onchange:cambiar(v=>r.esfuerzo=v)},...(xs.length?[...(xs.includes(r.esfuerzo)?[]:[h('option',{value:''},'Normal')]),...xs.map(x=>h('option',{value:x},ESFUERZOS[x]||x))]:[h('option',{},'Único')]));if(xs.length)e.value=r.esfuerzo||'';
  return[m,e]}
const faltantes=()=>catalogo?conectados().filter(p=>p.falta).map(p=>h('p',{className:'nota'},`${p.nombre}: ${p.falta}`)):[h('p',{className:'nota'},'Buscando modelos disponibles')];
function menuModelos(){const on=enEquipo();abrirMenu($('equipo'),'',[h('div',{className:'modelos'},...on.flatMap(r=>[h('span',{},h('span',{className:'punto',c:r.color}),r.nombre),...selectores(r,()=>{menuModelos();panel()})])),...faltantes(),h('button',{onclick:()=>{$('menu').hidePopover();equipo();$('dialogo').showModal()}},'Editar equipo')])}

/* Equipo */
let relojRoles;
const guardarRoles=()=>{componer();clearTimeout(relojRoles);relojRoles=setTimeout(intentar(()=>invoke('guardar_roles',{roles})),300)};
function equipo(){const r=roles.find(r=>r.id===rolSel)||roles[0],[mo,es]=selectores(r,equipo);
  $('dialogo').replaceChildren(h('div',{className:'dos'},h('nav',{},h('h2',{},'Equipo'),...roles.map(x=>h('button',{className:x.activo?'':'fuera',c:x.color,'aria-current':x===r,onclick:()=>{rolSel=x.id;equipo()}},h('span',{className:'punto'}),x.nombre)),
    h('button',{className:'tenue',onclick:()=>{rolSel='r'+Date.now();roles.push({id:rolSel,nombre:'Rol nuevo',color:COLORES[roles.length%6],...(({motor,modelo,esfuerzo})=>({motor,modelo,esfuerzo}))(roles.find(r=>r.tipo==='director')),tipo:'control',activo:true,instrucciones:'Describe qué debe comprobar este rol.'});guardarRoles();equipo();$('r-n').select()}},icono('mas'),'Agregar rol')),
    h('div',{},h('p',{className:'tenue'},TAREA[r.tipo]),campo('r-n','Nombre',h('input',{value:r.nombre,maxLength:30,onchange:e=>{r.nombre=e.target.value.trim()||'Sin nombre';guardarRoles();equipo()}})),h('div',{className:'par'},campo('r-m','Modelo',mo),campo('r-e','Esfuerzo',es)),...faltantes(),campo('r-i','Instrucciones',h('textarea',{value:r.instrucciones,oninput:e=>{r.instrucciones=e.target.value;guardarRoles()}})),
      h('div',{className:'acciones'},['control','junior','tutor','consultor','probador'].includes(r.tipo)?h('button',{className:'borde',onclick:()=>{r.activo=!r.activo;guardarRoles();equipo()}},r.activo?'Sacar del equipo':'Incluir en el equipo'):null,h('span',{className:'hueco'}),h('button',{className:'blanco',onclick:()=>$('dialogo').close()},'Listo')))))}
$('equipo').onclick=menuModelos;
$('dialogo').onclose=()=>panel();
$('dialogo').onclick=e=>{if(e.target===$('dialogo'))$('dialogo').close()};

function todo(){acomodar();pestanas();lado();hilo();componer();panel()}
/* Imágenes adjuntas y archivos fuera del proyecto */
const adjuntos={};
function verAdjuntos(){const v=adjuntos[clave()]||[],e=$('adjuntos');e.hidden=!v.length;e.replaceChildren(...v.map(a=>h('div',{className:'foto'},h('button',{type:'button',title:'Ver la imagen',onclick:()=>verFoto(a.url)},h('img',{src:a.url,alt:'Imagen por enviar'})),h('button',{type:'button',className:'quitar',title:'Quitar','aria-label':'Quitar imagen',onclick:()=>{adjuntos[clave()]=v.filter(x=>x!==a);URL.revokeObjectURL(a.url);verAdjuntos();$('texto').focus()}},icono('x')))))}
const adjuntar=intentar(async archivos=>{const k=clave();if(!proyecto)return;for(const f of archivos){if((adjuntos[k]||[]).length>=8)throw'Puedes adjuntar hasta 8 imágenes por mensaje.';const nombre=await invoke('adjuntar',new Uint8Array(await f.arrayBuffer()));(adjuntos[k]??=[]).push({nombre,url:URL.createObjectURL(f)});verAdjuntos()}});
$('adjuntar').append(icono('imagen'));$('adjuntar').onclick=()=>$('elegir-imagen').click();
$('elegir-imagen').onchange=e=>{adjuntar([...e.target.files]);e.target.value=''};
$('texto').onpaste=e=>{const f=[...e.clipboardData.files].filter(f=>f.type.startsWith('image/'));if(f.length&&!e.clipboardData.getData('text/plain')){e.preventDefault();adjuntar(f)}};
const trae=e=>e.dataTransfer?.types.includes('Files');
document.addEventListener('dragover',e=>{if(trae(e)){e.preventDefault();$('componer').classList.add('soltar')}});
document.addEventListener('dragleave',e=>{if(!e.relatedTarget)$('componer').classList.remove('soltar')});
document.addEventListener('drop',e=>{if(!trae(e))return;e.preventDefault();$('componer').classList.remove('soltar');if($('cuerpo').hidden)return;const f=[...e.dataTransfer.files];f.length&&adjuntar(f)});
let avisado='';
// Mejor avisar antes de enviar: el agente diría que el archivo no existe.
function avisarFuera(fs,texto){const p=proyecto,cs=[...new Set(fs.map(f=>f.carpeta).filter(Boolean))],e=$('fuera'),cerrar=()=>{e.hidden=true};avisado=texto;e.hidden=false;
  e.replaceChildren(h('p',{},'El equipo no puede ver ',...fs.flatMap((f,i)=>[i?', ':'',h('code',{},f.ruta)]),fs.length===1?', porque está fuera del proyecto.':', porque están fuera del proyecto.',cs.length?'':' Copia al proyecto lo que necesites.'),
    cs.length?h('p',{className:'tenue'},'Se compartiría ',...cs.flatMap((c,i)=>[i?', ':'',h('code',{},c)]),', solo para leer.'):null,
    h('div',{},cs.length?h('button',{type:'button',className:'blanco',onclick:intentar(async()=>{const c=ajustes.proyectos[p]={...base(),...ajustes.proyectos[p]};c.carpetas=[...new Set([...c.carpetas,...cs])];await guardarAjustes();cerrar();$('componer').requestSubmit()})},'Dar acceso y enviar'):null,h('button',{type:'button',className:'borde',onclick:()=>{cerrar();$('componer').requestSubmit()}},'Enviar igual'),h('button',{type:'button',onclick:()=>{cerrar();avisado='';$('texto').focus()}},'Cancelar')))}

/* Uso de los modelos */
const enCuanto=ms=>{const m=Math.max(1,Math.round((ms-Date.now())/60000));return m<60?m+' min':m<2880?Math.round(m/60)+' h':Math.round(m/1440)+' días'};
const cifra=n=>n<1000?String(n):n<1e6?(n/1e3).toLocaleString('es',{maximumFractionDigits:n<1e4?1:0})+' mil':(n/1e6).toLocaleString('es',{maximumFractionDigits:1})+' M';
let periodo=1;
async function verUso(){const filas=h('div',{}),cuentas=h('div',{className:'cuentas'}),tramos=h('div',{className:'vistas mini'});let datos=null;
  const tabla=()=>{tramos.replaceChildren(...[[1,'Hoy'],[7,'7 días'],[30,'30 días']].map(([d,t])=>h('button',{'aria-pressed':d===periodo,onclick:()=>{periodo=d;tabla()}},t)));if(!datos)return;
    const desde=new Date;desde.setHours(0,0,0,0);desde.setDate(desde.getDate()-periodo+1);const por=new Map;for(const f of datos){if(f.hora*36e5<desde)continue;const k=f.motor+'|'+f.modelo,x=por.get(k)||{...f,turnos:0,entrada:0,cache:0,salida:0};for(const c of['turnos','entrada','cache','salida'])x[c]+=f[c];por.set(k,x)}
    const xs=[...por.values()].sort((a,b)=>b.entrada+b.salida-a.entrada-a.salida);
    filas.replaceChildren(xs.length?h('table',{className:'uso'},h('thead',{},h('tr',{},...['Modelo','Turnos','Leyó','Releyó','Escribió'].map(t=>h('th',{scope:'col'},t)))),h('tbody',{},...xs.map(x=>{const p=catalogo?.find(p=>p.id===x.motor);return h('tr',{},h('th',{scope:'row'},p?.modelos.find(m=>m.id===x.modelo)?.nombre||x.modelo,h('span',{className:'tenue'},p?.nombre||x.motor)),...['turnos','entrada','cache','salida'].map(c=>h('td',{title:x[c].toLocaleString('es')},c==='turnos'?String(x[c]):cifra(x[c]))))}))):h('p',{className:'tenue'},periodo===1?'Hoy el equipo aún no trabaja.':'No hay uso en estos días.'))};
  const limite=l=>{const v=typeof l.vuelve==='number'?l.vuelve*1000:Date.parse(l.vuelve),paso=v<Date.now(),u=paso?0:Math.min(1,l.usado),n=Math.round(u*100);
    return h('li',{},h('span',{},l.ventana),h('meter',{min:0,max:1,value:u,className:u>=.9?'lleno':u>=.7?'alto':'','aria-label':`${l.grupo} ${l.ventana}: ${n} % usado`}),h('strong',{},n+' %'),h('span',{className:'tenue'},paso?'Ya se renovó':v?'Se renueva en '+enCuanto(v):''))};
  const cuenta=p=>{const c=h('section',{},h('h3',{},p.nombre),h('p',{className:'tenue'},'Consultando'));invoke('cuota',{motor:p.id}).then(q=>{const g=Map.groupBy(q.limites,l=>l.grupo);
      c.replaceChildren(h('h3',{},p.nombre),...(q.limites.length?[...g].flatMap(([t,ls])=>[t?h('p',{className:'grupo'},t):null,h('ul',{className:'limites'},...ls.map(limite))]).filter(Boolean):[h('p',{className:'tenue'},p.id==='claude'?'Aparecerá después del próximo mensaje que use Claude.':'No informa límites.')]),q.visto&&q.limites.length?h('p',{className:'nota'},`Dato de ${Date.now()-q.visto*1000<60000?'ahora':'hace '+hace(q.visto*1000)}. Claude solo lo informa al trabajar.`):'')},e=>c.replaceChildren(h('h3',{},p.nombre),h('p',{className:'tenue'},String(e))));return c};
  const con=conectados().filter(p=>['claude','codex','gemini'].includes(p.id));cuentas.append(...(con.length?con.map(cuenta):[h('p',{className:'tenue'},catalogo?'Ninguno de tus modelos conectados tiene un límite que consultar.':'Aún se están buscando tus modelos. Vuelve a abrir esta pantalla en unos segundos.')]));
  pantalla({salir},h('h1',{},'Uso de los modelos'),h('div',{className:'acciones'},h('button',{className:'blanco',onclick:salir},'Listo')),h('h2',{},'Límites de tus cuentas'),h('p',{className:'nota'},'Cuenta todo lo que usas con cada cuenta, también fuera de NexoADE.'),cuentas,h('h2',{},'Tokens usados en NexoADE'),tramos,filas,h('p',{className:'nota'},'Según lo que informa cada programa. «Releyó» es texto que el modelo ya tenía en memoria y gasta mucho menos. Copilot solo informa lo que escribe. No incluye los turnos que se detienen o fallan.'));
  tabla();datos=await invoke('uso');tabla()}
$('uso').append(icono('uso'));$('uso').onclick=intentar(verUso);

let enviando=false;
$('componer').onsubmit=intentar(async e=>{e.preventDefault();const m=chat();if(m?.estado==='viva')return invoke('detener',{id:m.id});const p=proyecto,k=clave(),fs=adjuntos[k]||[],texto=$('texto').value.trim()||(fs.length?'Mira la imagen adjunta.':'');if(!texto||enviando)return;
  enviando=true;try{if(avisado!==texto){const x=await invoke('fuera',{id:m?.id??null,proyecto:p,texto});if(x.length&&clave()===k)return avisarFuera(x,texto)}$('fuera').hidden=true;clearTimeout(relojRoles);await invoke('guardar_roles',{roles});const id=await invoke('enviar',{id:m?.id??null,proyecto:p,texto,entrevista:m?m.entrevista:!!ideas[p],imagenes:fs.map(a=>a.nombre)});
    avisado='';fs.forEach(a=>URL.revokeObjectURL(a.url));delete adjuntos[k];delete borradores[k];delete ideas[p];if(clave()===k){$('texto').value='';irA(p,id)}else if(!m)abierto[p]??=id}finally{enviando=false}});
$('texto').onkeydown=e=>{if(e.key==='Enter'&&!e.shiftKey&&!e.isComposing){e.preventDefault();if(chat()?.estado!=='viva')$('componer').requestSubmit()}};
$('texto').oninput=()=>{medirTexto();if(!$('fuera').hidden){$('fuera').hidden=true;avisado=''}};
$('abrir').onclick=()=>menuAbrir($('abrir'));$('ajustes').onclick=()=>enAjustes()?cerrarPantalla():configuracion();$('ajustes').append(icono('ajustes'));$('ver-lado').onclick=()=>alternar('chats');$('ver-panel').onclick=alternarApoyo;
$('abrir').append(icono('mas'));$('ver-lado').append(icono('lado'));$('ver-panel').append(icono('panel'));
document.addEventListener('keydown',e=>{if(!e.ctrlKey||e.altKey||$('dialogo').open||$('salida').open||$('nuevo-pr').open||!$('pantalla').hidden)return;const k=e.key.toLowerCase(),i=proyectos.indexOf(proyecto),n=proyectos.length;
  const f=k==='s'?intentar(()=>seVe('archivos')&&E.ed&&guardarEdicion(E.ed.clave)):k==='t'?abrir:k==='w'?()=>proyecto&&cerrar(proyecto):k==='n'?()=>proyecto&&irA(proyecto,null):k==='b'?()=>alternar('chats'):k==='j'?alternarApoyo:k==='e'?()=>alternar('archivos'):k==='tab'&&n?()=>irA(proyectos[(i+(e.shiftKey?n-1:1))%n]):/^[1-9]$/.test(k)&&proyectos[k-1]?()=>irA(proyectos[k-1]):null;
  if(f){e.preventDefault();f()}});

intentar(async()=>{iniciarMosaicos();
  let pendiente=false;await listen('mision',({payload:m})=>{recibir(m);if(pendiente)return;pendiente=true;requestAnimationFrame(()=>{pendiente=false;pestanas();lado();hilo();componer();panel()})});
  buscarModelos().then(()=>{if(!ajustes.configurado||!$('pantalla').hidden)return;if(ordenarRelevos())guardarAjustes().catch(error);panel();if($('menu').matches(':popover-open')&&!$('menu').className)menuModelos();if($('dialogo').open)equipo()});
  ajustes=await invoke('ajustes');roles=await invoke('roles');actual=await invoke('novedades');pref('borradores',{});(await invoke('listar')).forEach(recibir);if(!pref('proyectos')){proyectos=[...new Set([...chats.values()].map(m=>m.repo))];proyecto=proyectos[0]??null}const antes=pref('version');pref('version',actual.version);avisarVersion();if(!ajustes.configurado)configuracion();else if(antes!==actual.version&&actual.notas)verNovedades();else inicio()})();
function inicio(){irA(proyecto,proyecto?suyos(proyecto)[0]?.id:undefined)}
