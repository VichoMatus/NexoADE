// Cómo se dibuja una conversación. Lo comparten la app y la página del celular.
// Cada una define aparte: enlace, respuestasPr, intentar, chat y respuestas.
const COLORES=['verde','lila','ambar','azul','coral','cian'],ESFUERZOS={none:'Sin razonar',low:'Bajo',medium:'Medio',high:'Alto',xhigh:'Muy alto',max:'Máximo',ultra:'Ultra',on:'Razonando'};
// El chat general no tiene proyecto: es una carpeta vacía en los datos de NexoADE.
const esGeneral=r=>/\/dev\.nexoade\.escritorio\/general$/.test(r||'');
const nombreDe=r=>esGeneral(r)?'Chat general':r.split('/').filter(Boolean).pop()||r;
const saludoAhora=()=>{const x=new Date().getHours();return x>=5&&x<12?'Buenos días':x>=12&&x<20?'Buenas tardes':'Buenas noches'};
const colorDe=r=>COLORES[[...r].reduce((a,c)=>(a*31+c.charCodeAt(0))>>>0,7)%COLORES.length];
const siglas=r=>{const n=nombreDe(r),p=n.match(/[A-ZÁÉÍÓÚÑ]?[a-záéíóúñ0-9]+|[A-ZÁÉÍÓÚÑ]+/g)||[n];return(p.length>1?p[0][0]+p[1][0]:n.slice(0,2)).toUpperCase()};
const reloj=t=>`${Math.floor(t/60)}:${String(Math.floor(t%60)).padStart(2,'0')}`;
function hace(ms){const m=(Date.now()-ms)/60000;return m<1?'ahora':m<60?Math.floor(m)+' min':m<1440?Math.floor(m/60)+' h':Math.floor(m/1440)+' d'}
const ahora=m=>m.estado==='viva'?m.t+(performance.now()-m.recibida)/1000:m.t;
const rolDe=(m,id)=>m.roles.find(r=>r.id===id);
const vivas=m=>m.notas.filter(n=>n.fin==null);

// Markdown mínimo, siempre como texto y nunca como HTML.
const MARCAS=/`([^`\n]+)`|\*\*((?:[^*\n]|\*(?!\*))+)\*\*|(?<![\w*])\*(?![\s*])([^*\n]*[^*\s])\*(?![\w*])|!?\[([^\[\]\n]+)\]\(<?((?:[^()\n<>]|\([^()\n]*\))+)>?\)/g;
function linea(t){const r=[];let i=0;for(const m of t.matchAll(MARCAS)){r.push(t.slice(i,m.index),m[1]!=null?enCodigo(m[1]):m[2]!=null?h('strong',{},linea(m[2])):m[3]!=null?h('em',{},linea(m[3])):enlace(m[4],m[5]));i=m.index+m[0].length}r.push(t.slice(i));return r.filter(x=>x!=='')}
// Una ruta larga se muestra solo con su nombre, su línea y su ícono. Completa, al pasar el mouse.
const RUTA=/^((?:[~.\w@+-]*\/)*[\w@.+-]+\.[A-Za-z]\w{0,11})((?::\d[\d,:– -]*)?)$/;
function enCodigo(t){const m=t.match(RUTA);if(!m||!m[1].includes('/')&&!m[2])return h('code',{},t);const e=enlace(m[1].split('/').pop()+m[2],m[1]);e.title=t;return e}

// El mensaje como lo escribió el agente, en Markdown, con lo que se ve aparte del texto.
function textoDe(s){const l=s.leccion,e=s.entrevista,sin=x=>x.filter(Boolean).join('\n\n');
  if(l)return sin(['# '+l.titulo,l.resumen,...l.pasos.map(p=>`**${p.agente}:** ${p.que} ${p.porque}`),...l.codigo.map(c=>`${c.archivo}\n\`\`\`\n${c.codigo}\n\`\`\`\n${c.explicacion}`),...l.conceptos.map(c=>`**${c.nombre}:** ${c.explicacion}`)]);
  return e?sin([s.texto,e.plan||e.preguntas.map((q,i)=>`${i+1}. ${q.pregunta}`).join('\n')]):s.texto}

/* Entrevista sobre una idea */
const TEMAS=['problema','usuarios','alcance','pantallas','datos','tecnología','límites','riesgos'];
const mandar=(m,texto,entrevista)=>intentar(()=>invoke('enviar',{id:m.id,proyecto:m.repo,texto,entrevista,imagenes:[]}))();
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
function tablaTexto(l){const ls=l.split('\n'),i=ls.findIndex((x,j)=>j&&ls[j-1].includes('|')&&/^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/.test(x)&&celdas(x).length===celdas(ls[j-1]).length&&x.includes('|'));if(i<1)return null;
  let f=i+1;while(f<ls.length&&ls[f].includes('|'))f++;const lado=celdas(ls[i]).map(c=>/^-+:$/.test(c)?'text-align:right':/^:-+:$/.test(c)?'text-align:center':''),fila=(x,t)=>{const c=celdas(x);return h('tr',{},...lado.map((s,j)=>h(t,{style:s},...linea(c[j]||''))))};
  return[...documento(ls.slice(0,i-1).join('\n')),h('div',{className:'tabla-chat'},h('table',{},h('thead',{},fila(ls[i-1],'th')),h('tbody',{},...ls.slice(i+1,f).map(x=>fila(x,'td'))))),...documento(ls.slice(f).join('\n'))]}
// `orden` dibuja los bloques de terminal que se pueden ejecutar.
const documento=(t,orden)=>t.split(/^```([^\n]*)\n([\s\S]*?)^```[ \t]*$/m).flatMap((b,i,v)=>i%3===1?[]:i%3===2?[orden&&b.trim()&&/^(bash|sh|shell|zsh|cmd|bat|batch)$/i.test(v[i-1].trim())?orden(b.trimEnd()):bloque(b.trimEnd())]:b.split(/\n[ \t]*\n|\n(?=[ \t]*(?:#{1,6}\s|[-*]\s|\d+[.)]\s|-{3,}[ \t]*(?:\n|$)))|(?<=^[ \t]*(?:#{1,6}\s.*|-{3,}[ \t]*))\n/m).filter(l=>l.trim()).flatMap(l=>{const tb=tablaTexto(l);if(tb)return tb;const c=l.match(/^\s*#{1,6}\s+([\s\S]*)/),v=l.match(/^(\s*)([-*]|\d+[.)])\s+([\s\S]*)/);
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
function plegable(t,k){const p=h('div',{className:'burbuja'},documento(t));if(t.length<900&&t.split('\n').length<13)return[p];const b=h('button',{className:'mas-texto',onclick:()=>{desplegados.has(k)?desplegados.delete(k):desplegados.add(k);ver();if(!desplegados.has(k))p.scrollIntoView({block:'nearest'})}}),
  ver=()=>{const ab=desplegados.has(k);p.className='burbuja'+(ab?'':' corto');b.textContent=ab?'Ver menos':'Ver más';b.setAttribute('aria-expanded',ab)};ver();return[p,b]}
const fotos=new Map;
function fotoDe(id,n){const k=id+'/'+n,i=h('img',{alt:'Imagen adjunta'}),b=h('button',{className:'foto',title:'Ver la imagen',onclick:()=>verFoto(i.src)},i);
  if(!fotos.has(k))fotos.set(k,invoke('imagen',{id,nombre:n}).then(d=>URL.createObjectURL(new Blob([d]))));fotos.get(k).then(u=>i.src=u,()=>{fotos.delete(k);b.replaceChildren('Imagen no disponible');b.disabled=true});return b}
// El nombre guardado empieza con un número para no repetirse.
const archivoDe=n=>{const t=n.replace(/^\d+-\d+-/,'');return h('span',{className:'archivo-adjunto',title:t},typeof iconoArchivo==='function'?iconoArchivo(t):null,h('span',{},t))};
function verFoto(src){const d=h('div',{id:'foto',popover:'auto',onclick:()=>d.hidePopover(),ontoggle:e=>e.newState==='closed'&&d.remove()},h('img',{src,alt:'Imagen adjunta'}));document.body.append(d);d.showPopover()}

// Después de probar la app, la persona cuenta lo que NexoADE no puede ver y el equipo sigue desde ahí.
function trasProbar(m,s,i){const p=s.prueba;if(!p||i!==m.mensajes.length-1||m.estado==='viva')return null;
  const pedir=texto=>intentar(()=>invoke('enviar',{id:m.id,proyecto:m.repo,texto,entrevista:false,imagenes:[]}));
  return h('div',{className:'acciones-prueba'},p.falla?h('button',{type:'button',className:'blanco',onclick:pedir(p.comando?'El comando que ejecutó NexoADE falló. Encuentra la causa y corrígela.':'Al probar la app pasó lo que anotó NexoADE. Encuentra la causa y corrígela.')},'Que el equipo lo corrija'):null,
    p.comando?null:h('button',{type:'button',className:'borde',onclick:pedir('Abrí la app con «Probar», pero no apareció nada en pantalla. Revisa en el código cómo se abre de verdad: qué programa la inicia y qué la hace visible. Si el comando de «Probar» no es el correcto, dime cuál usar. Si es un error del código, corrígelo.')},'No apareció en pantalla'),
    !p.comando&&typeof probarApp==='function'?h('button',{type:'button',className:'borde',onclick:()=>probarApp(m,true)},'Cambiar el comando'):null,
    p.quedaron&&typeof probando==='object'?h('button',{type:'button',className:'borde',onclick:e=>{e.target.disabled=true;invoke('cerrar_restos',{marca:p.marca}).then(()=>e.target.textContent='Procesos cerrados',x=>error(x))}},p.quedaron===1?'Cerrar ese proceso':'Cerrar esos procesos'):null)}
// Lo que la persona tiene sin commit: guardarlo aquí mismo o seguir sin eso.
const ESTADOS_GIT={'??':'Nuevo',A:'Nuevo',D:'Borrado'},DELICADO=/(^|\/)(\.env(\.(?!example|sample)[^/]*)?|id_[a-z0-9]+|[^/]*\.(pem|key|p12|keystore)|credentials[^/]*\.json)$/i;
function sinCommit(m,s,i){if(!s.sin_commit||i!==m.mensajes.length-1||m.estado==='viva')return null;const muestra=typeof verCommit==='function',k='commit'+m.id+i,lista=h('ul',{className:'pendientes'}),aviso=h('p',{className:'peligro',hidden:true}),titulo=h('input',{className:'entrada','aria-label':'Qué cambiaste',value:respuestas[k]??'Mis cambios antes del trabajo del equipo',oninput:e=>respuestas[k]=e.target.value});
  invoke('pendientes',{id:m.id}).then(xs=>{lista.replaceChildren(...xs.slice(0,200).map(([e,r])=>h('li',{},h('span',{className:'tenue'},ESTADOS_GIT[e]||'Modificado'),h('span',{},r))),xs.length>200?h('li',{className:'tenue'},`Y ${xs.length-200} más`):'');const d=xs.filter(([,r])=>DELICADO.test(r)).map(x=>x[1]);aviso.hidden=!d.length;aviso.textContent=d.length?`Puede haber claves en ${d.join(', ')}. Si no deben quedar en el historial, agrégalos antes a .gitignore.`:''},e=>lista.replaceChildren(h('li',{},String(e?.message||e))));
  const bs=[],haz=f=>intentar(async()=>{bs.forEach(b=>b.disabled=true);try{await f()}finally{bs.forEach(b=>b.disabled=false)}}),sigue=texto=>invoke('enviar',{id:m.id,proyecto:m.repo,texto,entrevista:m.entrevista,imagenes:[]});
  bs.push(h('button',{type:'button',className:'blanco',onclick:haz(async()=>{const seguir=()=>sigue('Guardé mis cambios en un commit. Sigue con lo que te pedí.');if(muestra)return verCommit({m,mios:true,sugerido:'Mis cambios antes del trabajo del equipo',boton:'Guardar y seguir',listo:seguir});await invoke('guardar_mios',{id:m.id,titulo:titulo.value});await seguir()})},muestra?'Ver el commit y guardar':'Guardar en un commit y seguir'),h('button',{type:'button',className:'borde',onclick:haz(async()=>{await invoke('seguir_sin_mios',{id:m.id});await sigue('Sigue sin mis cambios sin commit.')})},'Seguir sin ellos'));
  return h('div',{className:'permiso',role:'group','aria-label':'Cambios sin commit'},h('strong',{},s.sin_commit===1?'Tienes un archivo sin commit':`Tienes ${s.sin_commit} archivos sin commit`),lista,aviso,muestra?null:titulo,h('p',{className:'tenue'},'El commit queda en tu rama actual, solo en tu computador. No se sube a GitHub.'),h('div',{},...bs))}
// Un proyecto sin Git se prepara aquí mismo, en vez de mandar a la persona a la terminal.
function sinGit(m,s,i){if(!s.sin_git||i!==m.mensajes.length-1||m.estado==='viva')return null;
  const b=h('button',{type:'button',className:'blanco',onclick:intentar(async()=>{b.disabled=true;b.textContent='Preparando';try{await invoke('preparar_git',{id:m.id});await invoke('enviar',{id:m.id,proyecto:m.repo,texto:'Listo, ya usa Git. Sigue con lo que te pedí.',entrevista:m.entrevista,imagenes:[]});if(typeof leerRepo==='function')leerRepo()}finally{b.disabled=false;b.textContent='Preparar y seguir'}})},'Preparar y seguir');
  return h('div',{className:'permiso',role:'group','aria-label':'Preparar el proyecto'},h('strong',{},'NexoADE lo prepara por ti'),h('p',{className:'tenue'},'Crea un repositorio Git en esta carpeta y guarda tus archivos en un primer commit. Queda solo en tu computador: no se sube a GitHub. Las claves y las dependencias no se incluyen.'),h('div',{},b))}
// Un comando del equipo lo ejecuta NexoADE o la propia persona en su terminal: ella elige. Solo en el computador, viéndolo completo.
const aMano=new Set;
function elegirQuien(m,o,no){const k=m.id+'\n'+o,corre=typeof probando==='object'?probando.get(m.id)?.orden:null,admin=/\bsudo\b/.test(o),general=esGeneral(m.repo),mano=aMano.has(k),decir=texto=>invoke('enviar',{id:m.id,proyecto:m.repo,texto,entrevista:false,imagenes:[],permiso:permisoTotal()});
  if(corre===o)return[h('p',{className:'nota'},'NexoADE lo está ejecutando. El resultado quedará en el chat.'),h('div',{className:'quien'},h('button',{type:'button',className:'borde',onclick:intentar(()=>invoke('cerrar_prueba',{id:m.id}))},'Detener'))];
  const chat=['Que lo ejecute el chat',mano?'borde':'blanco',()=>invoke('ejecutar_orden',{id:m.id,orden:o,permiso:permisoTotal()})],yo=[mano?'Escribirlo otra vez en la terminal':'Lo ejecuto yo','borde',async()=>{aMano.add(k);hilo(true);await escribirEnTerminal(m.worktree?m.id:null,o)}],
    v=[mano?['Ya lo ejecuté','blanco',()=>decir('Ya lo ejecuté yo en la terminal.')]:null,admin||corre?null:chat,yo,no&&!mano?['No ejecutar','borde',()=>decir('No lo ejecutes. Busca otra forma o explícame más.')]:null].filter(Boolean),
    e=h('div',{className:'quien'},...v.map(([t,c,f])=>h('button',{type:'button',className:c,onclick:intentar(async()=>{const bs=e.querySelectorAll('button');bs.forEach(x=>x.disabled=true);try{await f()}finally{bs.forEach(x=>x.disabled=false)}})},t)));
  return[h('p',{className:'nota'},mano?'El comando quedó escrito en la terminal de NexoADE. Revísalo y presiona Enter ahí. Si algo falla, pega aquí lo que muestre.':admin?'Pide tu clave de administrador, así que se ejecuta en tu terminal.':`Corre con tus permisos en ${general?'tu carpeta personal':m.worktree?'la copia del equipo':'la carpeta del proyecto'}. ${corre?'Para que lo ejecute el chat, primero cierra lo que está abierto, encima del mensaje.':'Si lo ejecuta el chat, el equipo lee el resultado.'}`),e]}
const enPc=()=>typeof abrirTerminal==='function';
function ordenPropuesta(m,s,i){const o=s.orden;if(!o)return null;
  if(i!==m.mensajes.length-1||m.estado==='viva')return h('div',{className:'orden-propuesta'},bloque(o.orden));
  return h('div',{className:'permiso orden-propuesta',role:'group','aria-label':'Comando propuesto'},h('strong',{},'¿Quién ejecuta este comando?'),o.para?h('p',{className:'tenue'},o.para):null,bloque(o.orden),...(enPc()?elegirQuien(m,o.orden,true):[h('p',{className:'nota'},'Elígelo en tu computador.')]))}
// Los bloques de terminal del Director y de quien programa, mientras la persona no haya escrito otra cosa.
const bloqueOrden=(m,r,i)=>enPc()&&['director','editor','junior'].includes(r.tipo)&&m.estado!=='viva'&&i>m.mensajes.findLastIndex(x=>x.rol==='yo')?o=>h('div',{className:'permiso orden-propuesta',role:'group','aria-label':'Comando para ejecutar'},bloque(o),...elegirQuien(m,o)):null;
// Las carpetas que el equipo pidió desde tu último mensaje, juntas al final de lo que dijo.
const pideCarpetas=x=>x.acceso?.length||x.escritura?.length;
function permiso(m,i){const desde=m.mensajes.findLastIndex(x=>x.rol==='yo');if(!pideCarpetas(m.mensajes[i])||i!==m.mensajes.findLastIndex(pideCarpetas)||i<desde||m.estado==='viva')return null;
  const todas=k=>[...new Set(m.mensajes.slice(desde).flatMap(x=>x[k]||[]))],cambia=todas('escritura'),lee=todas('acceso').filter(c=>!cambia.includes(c)),cs=[...lee,...cambia],esta=v=>v.length===1?'esta carpeta':'estas carpetas';
  const seguir=f=>intentar(async()=>{const bs=e.querySelectorAll('button');bs.forEach(x=>x.disabled=true);try{await f()}finally{bs.forEach(x=>x.disabled=false)}}),decir=texto=>invoke('enviar',{id:m.id,proyecto:m.repo,texto,entrevista:m.entrevista,imagenes:[]});
  const dar=async escribe=>{for(const carpeta of lee)await invoke('permitir_carpeta',{id:m.id,carpeta,escribir:false});if(escribe)for(const carpeta of cambia)await invoke('permitir_carpeta',{id:m.id,carpeta,escribir:true});
    await decir([lee.length?`Ya puedes leer ${lee.join(', ')}`:'',cambia.length?`${escribe?'Ya puedes crear y cambiar archivos en':'No te daré permiso para cambiar archivos en'} ${cambia.join(', ')}`:'',escribe||!cambia.length?'Sigue con lo que te pedí.':'Sigue sin eso y dime qué cambia.'].filter(Boolean).join('\n'))};
  const e=h('div',{className:'permiso',role:'group','aria-label':'Permiso para usar otra carpeta'},
    ...(lee.length?[h('strong',{},`¿Dejas que el equipo lea ${esta(lee)}?`),...lee.map(c=>h('code',{},c))]:[]),
    ...(cambia.length?[h('strong',{},`¿Dejas que el equipo cree y cambie archivos en ${esta(cambia)}?`),...cambia.map(c=>h('code',{},c)),h('p',{className:'choca'},'Aquí no trabaja en una copia: lo que cambie queda hecho al instante y «Descartar» no lo deshace.')]:[]),
    cs.some(c=>/[\\/]\.config[\\/]/.test(c))?h('p',{className:'choca'},'Es la configuración de un programa. Revisa que no guarde claves, porque el modelo podrá leerla.'):null,
    h('p',{className:'tenue'},`Está fuera del proyecto. ${cambia.length?'':'Podrá leer todo lo que contiene, pero no cambiarlo. '}El permiso vale para todos los chats de este proyecto y puedes quitarlo en sus opciones.`),
    h('div',{},h('button',{type:'button',className:'blanco',onclick:seguir(()=>dar(true))},'Permitir y seguir'),
      lee.length&&cambia.length?h('button',{type:'button',className:'borde',onclick:seguir(()=>dar(false))},'Solo leer'):null,
      h('button',{type:'button',className:'borde',onclick:seguir(()=>decir(`No te daré acceso a ${cs.join(', ')}\nSigue sin eso y dime qué cambia.`))},'No permitir')));return e}
function mensaje(m,s,i){const r=rolDe(m,s.rol);if(s.rol==='yo')return h('article',{className:'msj yo'},s.imagenes?.length?h('div',{className:'fotos'},...s.imagenes.map(n=>/\.(png|jpg|gif|webp)$/.test(n)?fotoDe(m.id,n):archivoDe(n))):null,botonCopiar(s.texto,'Copiar mensaje'),...plegable(s.texto,m.id+'/'+i),s.skills?.length?h('ul',{className:'usadas','aria-label':'Skills usadas'},...s.skills.map(u=>h('li',{title:u.porque},icono('skill'),u.nombre))):null);
    if(!r)return h('article',{className:'msj sistema'+(s.alerta?' alerta':'')},documento(s.texto),botonCopiar(s.texto,'Copiar mensaje'),permiso(m,i),sinCommit(m,s,i),sinGit(m,s,i),trasProbar(m,s,i));
    return h('article',{className:'msj'+(s.alerta?' alerta':''),c:r.color},h('header',{},h('span',{className:'punto'}),r.nombre,s.alerta?' devolvió el trabajo':'',botonCopiar(textoDe(s),'Copiar mensaje')),s.leccion?leccion(s.leccion,m.id+'/'+i):['control','probador'].includes(r.tipo)?revision(s.texto,m.id+'/'+i):documento(s.texto,bloqueOrden(m,r,i)),s.imagenes?.length?h('div',{className:'fotos'},...s.imagenes.map(n=>fotoDe(m.id,n))):null,s.entrevista?entrevista(m,s.entrevista,i):null,permiso(m,i),ordenPropuesta(m,s,i),...(s.prs?.length?respuestasPr(m,i):[]))}

/* Al escribir: las listas se sangran y siguen solas, y Ctrl+B y Ctrl+I marcan lo seleccionado */
const PUNTO=/^([ \t]*)([-*•]|\d+[.)])([ \t]+)(.*)$/;
// `enter` es para el celular, donde esa tecla baja de línea en vez de enviar.
function ayudaAlEscribir(t,enter){const poner=(a,b,x)=>{t.setSelectionRange(a,b);if(!document.execCommand(x?'insertText':'delete',false,x)){t.setRangeText(x,a,b,'end');t.dispatchEvent(new Event('input'))}};
  const linea=()=>{const a=t.selectionStart,i=t.value.lastIndexOf('\n',a-1)+1,j=t.value.indexOf('\n',a),f=j<0?t.value.length:j;return{a,i,f,m:t.value.slice(i,f).match(PUNTO)}};
  const sigue=(sangria,p)=>/\d/.test(p)?sangria+(parseInt(p)+1)+p.at(-1)+' ':sangria+p+' ';
  // El que sigue al último punto numerado con esa misma sangría.
  const numero=(i,sangria)=>{for(const x of t.value.slice(0,i).split('\n').slice(0,-1).reverse()){const m=x.match(PUNTO);if(!m||m[1].length<sangria.length)break;if(m[1].length===sangria.length)return(parseInt(m[2])||0)+1}return 1};
  t.addEventListener('keydown',e=>{if(e.isComposing||e.altKey)return;const s=t.selectionStart,f=t.selectionEnd,sel=t.value.slice(s,f);
    if(e.ctrlKey){const marca={b:'**',i:'*'}[e.key.toLowerCase()];if(!marca||!sel.trim()||sel.includes('\n'))return;e.preventDefault();const con=sel.startsWith(marca)&&sel.endsWith(marca)&&sel.length>marca.length*2;const x=con?sel.slice(marca.length,-marca.length):marca+sel+marca;poner(s,f,x);t.setSelectionRange(s,s+x.length);return}
    if(sel)return;const l=linea();
    if(e.key===' '&&!l.m&&/^([-*•]|\d+[.)])$/.test(t.value.slice(l.i,s))){e.preventDefault();poner(l.i,s,'  '+t.value.slice(l.i,s)+' ');return}
    if(!l.m)return;const[,sangria,punto,,resto]=l.m,inicio=l.i+l.m[0].length-resto.length;
    if(e.key==='Enter'&&(e.shiftKey||enter)&&s>=inicio){e.preventDefault();resto.trim()?poner(s,s,'\n'+sigue(sangria,punto)):poner(l.i,l.f,'')}
    else if(e.key==='Tab'){e.preventDefault();const nueva=e.shiftKey?sangria.replace(/(\t| {1,2})$/,''):sangria+'  ',p=/\d/.test(punto)?numero(l.i,nueva)+punto.at(-1):punto,antes=l.m[0].length-resto.length,x=nueva+p+' ';poner(l.i,l.i+antes,x);const y=Math.max(l.i+x.length,s+x.length-antes);t.setSelectionRange(y,y)}
    else if(e.key==='Backspace'&&s===inicio){e.preventDefault();poner(l.i,s,'')}})}

/* Leer mientras el equipo trabaja */
// Cambia solo lo que es distinto: lo que se está leyendo, seleccionando o tiene abierto se queda como está.
// Lo que lleva campos o permisos se rehace siempre, porque sus botones dependen del estado del chat.
function renovar(e,nuevos){nuevos=nuevos.filter(Boolean);nuevos.forEach(n=>n.hecho=n.querySelector('input,textarea,.permiso')?NaN:n.outerHTML.replaceAll(' open=""',''));let viejos=[...e.children];
  // Una lista con tope pierde lo más antiguo: se quita de arriba sin mover lo que se está mirando.
  const k=nuevos.length?viejos.findIndex(v=>v.hecho===nuevos[0].hecho):-1;if(k>0){const y=e.scrollTop,alto=viejos[k].offsetTop-viejos[0].offsetTop;viejos.slice(0,k).forEach(v=>v.remove());e.scrollTop=y-alto;viejos=viejos.slice(k)}
  nuevos.forEach((n,i)=>{const v=viejos[i];if(!v)e.append(n);else if(v.hecho!==n.hecho)v.replaceWith(n)});viejos.slice(nuevos.length).forEach(v=>v.remove())}
// Sigue el final de `e` hasta que la persona sube, aunque sea un poco. Vuelve a seguirlo cuando ella regresa al final.
function seguidor(e,alCambiar=()=>{}){let y=0;const falta=()=>e.scrollHeight-e.scrollTop-e.clientHeight,s={si:true,
    // Llegar al final solo cuenta si se bajó: también se llega cuando el contenido se achica.
    mirar(){if(!e.clientHeight)return;const a=e.scrollTop;if(falta()<4){if(a>y||!a)s.si=true}else if(a<y)s.si=false;y=a;alCambiar(!s.si&&falta()>120)},
    bajar(){const x=getSelection();if(s.si&&(x.isCollapsed||!e.contains(x.anchorNode))){e.scrollTop=e.scrollHeight;y=e.scrollTop}alCambiar(!s.si&&falta()>120)},
    ir(){s.si=true;getSelection().removeAllRanges();s.bajar()},
    quedar(a){s.si=false;e.scrollTop=y=a;alCambiar(falta()>120)}};
  e.addEventListener('scroll',s.mirar);e.addEventListener('wheel',v=>{if(v.deltaY<0&&!v.ctrlKey&&e.scrollTop>0)s.si=false},{passive:true});return s}
// El chat, con su botón para volver a lo último.
function seguirChat(e){const b=h('button',{type:'button',id:'al-final',hidden:true,onclick:()=>s.ir()},'Ir a lo último'),s=seguidor(e,lejos=>{if(b.hidden===lejos)b.hidden=!lejos});$('pie').append(b);new ResizeObserver(s.bajar).observe(e);
  // Lo que llega más alto que la pantalla se lee desde el principio, no desde el final.
  s.poner=(m,nodos,otro)=>{s.mirar();const antes=otro?m.mensajes.length:s.cuantos,llegaron=m.mensajes.slice(antes);if(otro){$('hilo').replaceChildren();s.si=true}s.cuantos=m.mensajes.length;renovar($('hilo'),nodos);
    if(llegaron.some(x=>x.rol==='yo'||x.prueba))return s.ir();if(!s.si)return s.bajar();
    const ult=m.mensajes.at(-1),i=llegaron.length?antes:(ult?.leccion||ult?.entrevista)&&otro&&m.estado!=='viva'?m.mensajes.length-1:-1,u=i<0?null:$('hilo').children[i];
    if(u&&$('hilo').lastElementChild.getBoundingClientRect().bottom-u.getBoundingClientRect().top>e.clientHeight-40)s.quedar(e.scrollTop+u.getBoundingClientRect().top-e.getBoundingClientRect().top-16);else s.bajar()};return s}
