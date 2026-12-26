/* PRs de GitHub: ver, traer y crear. Todo pasa por `gh`, con la sesión de la persona. */
Object.assign(DIBUJOS,{pr:'M4.5 5.500v5M11.5 10.500V7c0-1.5-.800-2.3-2.3-2.300H7.500M9.2 2.700l-2 2 2 2M4.5 2.300a1.5 1.5 0 1 0 .01 0M4.5 10.700a1.5 1.5 0 1 0 .01 0M11.5 10.700a1.5 1.5 0 1 0 .01 0',mezcla:'M4.5 5.500v5M4.5 5.500c.5 2.7 2.5 3.7 5.5 3.700M4.5 2.300a1.5 1.5 0 1 0 .01 0M4.5 10.700a1.5 1.5 0 1 0 .01 0M11.5 7.700a1.5 1.5 0 1 0 .01 0',volver:'M10 3.500L5.5 8l4.5 4.5',recargar:'M13 8a5 5 0 1 1-1.5-3.600M13 2.500v3h-3',curso:'M8 5.500a2.5 2.5 0 1 0 .01 0'});
const G={proyecto:null,cerrados:false,sel:null,vista:'charla',listas:{},detalles:{},falla:null,codigo:null,entrando:false,leyendo:new Set};
const PRUEBAS={bien:['ok','Pruebas aprobadas'],mal:['x','Hay pruebas que fallan'],curso:['curso','Pruebas en curso'],omitida:['x','Omitida']};
const cerca=iso=>{const t=hace(Date.parse(iso));return t==='ahora'?t:'hace '+t};
const claveLista=()=>G.proyecto+'|'+G.cerrados,clavePr=()=>G.proyecto+'|'+G.sel;
const estadoPr=p=>p.estado==='MERGED'?['fusionado','Fusionado','mezcla']:p.estado==='CLOSED'?['cerrado','Cerrado','pr']:p.borrador?['borrador','Borrador','pr']:['abierto','Abierto','pr'];
const conjunto=xs=>xs.some(p=>p.estado==='mal')?'mal':xs.some(p=>p.estado==='curso')?'curso':xs.some(p=>p.estado==='bien')?'bien':null;
const signo=(e,solo)=>e?h('span',{className:'signo '+e,title:PRUEBAS[e][1],role:'img','aria-label':PRUEBAS[e][1]},icono(PRUEBAS[e][0])):solo||null;
const decision=r=>({APPROVED:h('span',{className:'suma'},'Aprobado'),CHANGES_REQUESTED:h('span',{className:'resta'},'Piden cambios')})[r]||null;

// Lo último que se leyó queda a la vista mientras llega lo nuevo.
async function pedir(clave,donde,f){if(G.leyendo.has(clave))return;G.leyendo.add(clave);pintarPRs();
  try{donde[clave]={...await f(),visto:Date.now()};if(clave.startsWith(G.proyecto+'|'))G.falla=null}catch(e){if(clave.startsWith(G.proyecto+'|'))G.falla=e?.texto!=null?e:{tipo:'otra',texto:String(e?.message||e)}}finally{G.leyendo.delete(clave);pintarPRs()}}
const leerPRs=()=>{const proyecto=G.proyecto,cerrados=G.cerrados;return proyecto&&pedir(claveLista(),G.listas,()=>invoke('prs',{proyecto,cerrados}))};
const leerPr=()=>{const proyecto=G.proyecto,numero=G.sel;return pedir(clavePr(),G.detalles,async()=>{const d=await invoke('ver_pr',{proyecto,numero});d.por=porArchivo(d.diff||'');return d})};
const recargarPRs=()=>G.sel?leerPr():leerPRs();
function verPr(n){if(G.proyecto!==proyecto)cambiarGithub();G.sel=n;G.vista='charla';G.falla=null;mostrar('prs');leerPr()}
function cambiarGithub(){Object.assign(G,{proyecto,sel:null,cerrados:false,falla:null})}
let prsVisto=false;
function panelPRs(){if(!seVe('prs')){prsVisto=false;return}const otro=G.proyecto!==proyecto;if(otro)cambiarGithub();if(prsVisto&&!otro)return;prsVisto=true;pintarPRs();const x=G.sel?G.detalles[clavePr()]:G.listas[claveLista()];if(!x||Date.now()-x.visto>30000)recargarPRs()}
addEventListener('focus',()=>{if(!seVe('prs')||!proyecto||G.entrando)return;const x=G.sel?G.detalles[clavePr()]:G.listas[claveLista()];if(G.falla||!x||Date.now()-x.visto>30000)recargarPRs()});

async function conectarGithub(){G.entrando=true;G.codigo=null;pintarPRs();try{await invoke('conectar_github');G.falla=null;G.entrando=false;await recargarPRs()}catch(e){if(e?.tipo!=='cancelado')error(e?.texto||e)}finally{G.entrando=false;G.codigo=null;pintarPRs()}}
listen('codigo',({payload:c})=>{G.codigo=c;pintarPRs()});
function avisoGithub(f){const caja=(...x)=>h('div',{className:'aviso-github'},...x),otra=h('button',{className:'borde',onclick:()=>recargarPRs()},'Intentar de nuevo');
  if(G.entrando)return caja(h('h3',{},'Conecta tu cuenta de GitHub'),G.codigo?h('p',{},'Escribe este código en la página de GitHub y acepta:'):h('p',{},'Pidiendo un código a GitHub'),G.codigo?h('code',{className:'codigo-github'},G.codigo):null,
    h('div',{className:'acciones'},G.codigo?h('button',{className:'blanco',onclick:intentar(()=>invoke('abrir_codigo'))},'Abrir la página de GitHub'):null,h('button',{onclick:()=>invoke('cancelar_github')},'Cancelar')));
  if(f.tipo==='falta')return caja(h('h3',{},'Falta el programa de GitHub'),h('p',{},'NexoADE usa ',h('code',{},'gh'),', el programa oficial de GitHub. Instálalo con el gestor de paquetes de tu sistema, donde se llama ',h('code',{},'gh'),' o ',h('code',{},'github-cli'),'.'),h('div',{className:'acciones'},otra));
  if(f.tipo==='sesion')return caja(h('h3',{},'Conecta tu cuenta de GitHub'),h('p',{},'Podrás ver los PRs del proyecto y crear los tuyos desde un chat. NexoADE no guarda tu clave: la sesión queda en el programa oficial de GitHub.'),h('div',{className:'acciones'},h('button',{className:'blanco',onclick:conectarGithub},'Conectar con GitHub')));
  if(f.tipo==='sin_repo')return caja(h('h3',{},f.texto),h('p',{},'Cuando su repositorio esté en GitHub, aquí verás sus PRs.'),h('div',{className:'acciones'},otra));
  return caja(h('p',{role:'alert'},f.texto),h('div',{className:'acciones'},otra))}

const iconoB=(i,t,f,girar)=>h('button',{className:'icono'+(girar?' gira':''),title:t,'aria-label':t,onclick:f},icono(i));
function filaPr(p){const[c,t,i]=estadoPr(p);return h('button',{className:'fila-pr','data-pr':p.numero,onclick:()=>verPr(p.numero)},h('span',{className:'estado-pr '+c,title:t,role:'img','aria-label':t},icono(i)),
  h('span',{className:'cuerpo-pr'},h('strong',{},p.titulo),h('span',{className:'tenue'},`#${p.numero} de ${p.autor}, ${cerca(p.actualizado)} `,decision(p.revision))),signo(conjunto(p.pruebas)))}
function listaPRs(){const l=G.listas[claveLista()],lee=G.leyendo.has(claveLista());
  return[h('div',{className:'cabeza-prs'},h('div',{className:'vistas mini'},...[[false,'Abiertos'],[true,'Cerrados']].map(([v,t])=>h('button',{'aria-pressed':G.cerrados===v,onclick:()=>{G.cerrados=v;G.falla=null;leerPRs()}},t))),h('span',{className:'tenue repo-pr',title:l?.repo||''},l?.repo||''),iconoB('recargar','Actualizar',leerPRs,lee)),
    h('div',{className:'lista-prs','data-baja':'lista'+G.cerrados},...(!l?[h('p',{className:'nada'},'Leyendo los PRs')]:l.prs.length?[...l.prs.map(filaPr),l.prs.length===50?h('p',{className:'nota'},'Se muestran los 50 más recientes.'):null]:[h('p',{className:'nada'},G.cerrados?'Aún no hay PRs cerrados.':'No hay PRs abiertos. Cuando guardes los cambios de un chat en su rama, podrás crear uno.')]))]}
// Las plantillas de PR traen instrucciones en comentarios HTML que GitHub no muestra.
const sinNotas=t=>t.replace(/<!--[\s\S]*?-->/g,'').trim();
const DIJO={aprobo:'aprobó los cambios',pidio:'pidió cambios',comento:'comentó',linea:'comentó en'};
function detallePr(){const d=G.detalles[clavePr()],lee=G.leyendo.has(clavePr()),p=d?.pr||Object.entries(G.listas).filter(([k])=>k.startsWith(G.proyecto+'|')).flatMap(([,l])=>l.prs).find(x=>x.numero===G.sel),volver=iconoB('volver','Volver a la lista',()=>{G.sel=null;G.falla=null;pintarPRs();const l=G.listas[claveLista()];if(!l||Date.now()-l.visto>30000)leerPRs()});
  const barra=h('div',{className:'cabeza-prs'},volver,h('span',{className:'tenue repo-pr'},'#'+G.sel),iconoB('recargar','Actualizar',leerPr,lee),iconoB('afuera','Ver en GitHub',intentar(()=>invoke('abrir_pr',{proyecto:G.proyecto,numero:G.sel}))));if(!p)return[barra,h('p',{className:'nada'},'Leyendo el PR')];
  const[c,t]=estadoPr(p),n=d?.por.size||0,vistas=[['charla','Conversación',d?.comentarios.length],['cambios','Cambios',n],['pruebas','Pruebas',p.pruebas.length]],abierto=p.estado==='OPEN',r=repos[G.proyecto],aqui=r?.actual===p.rama&&!d?.ajeno;
  const cuerpo=!d?[h('p',{className:'nada'},'Leyendo el PR')]:G.vista==='charla'?[h('article',{className:'msj dicho'},h('header',{},h('strong',{},p.autor),h('span',{className:'tenue'},'describió el cambio')),sinNotas(d.cuerpo)?documento(sinNotas(d.cuerpo)):h('p',{className:'tenue'},'Sin descripción.')),
      ...d.comentarios.map(x=>h('article',{className:'msj dicho '+x.tipo},h('header',{},h('strong',{},x.autor),h('span',{className:'tenue'},DIJO[x.tipo],' ',x.lugar?h('code',{},x.lugar):null,' ',cerca(x.fecha))),sinNotas(x.texto)?documento(sinNotas(x.texto)):null))]
    :G.vista==='cambios'?[...(d.diff==null?[h('p',{className:'nada'},'GitHub no entregó los cambios de este PR. Puede que sea demasiado grande: míralo en GitHub.')]:n?verArchivos(d.por):[h('p',{className:'nada'},'Este PR no cambia archivos.')]),d.recortado?h('p',{className:'nota'},'El cambio es muy grande y aquí se ve solo una parte.'):null]
    :p.pruebas.length?[h('ul',{className:'pruebas'},...[...p.pruebas].sort((a,b)=>['mal','curso','bien','omitida'].indexOf(a.estado)-['mal','curso','bien','omitida'].indexOf(b.estado)).map(x=>h('li',{},signo(x.estado),h('span',{},x.nombre),h('span',{className:'tenue'},{bien:'Aprobada',mal:'Falló',curso:'En curso',omitida:'Omitida'}[x.estado]))))]:[h('p',{className:'nada'},'Este repositorio no corre pruebas en sus PRs.')];
  return[barra,h('div',{className:'rollo-pr','data-baja':G.sel+G.vista},h('div',{className:'titulo-pr'},h('h2',{},p.titulo),h('p',{},h('span',{className:'etiqueta-pr '+c},t),h('span',{className:'tenue'},h('code',{},p.rama),' hacia ',h('code',{},p.base)),h('span',{},h('span',{className:'suma'},'+'+p.mas),' ',h('span',{className:'resta'},'−'+p.menos)),decision(p.revision)),
      d?.choca&&abierto?h('p',{className:'choca'},`Choca con ${p.base}: hay que resolver los conflictos antes de fusionarlo.`):null,
      abierto?h('div',{className:'acciones'},h('button',{className:'borde',disabled:aqui,title:'Cambia tu carpeta a la rama de este PR para probarlo',onclick:e=>traerPr(e.currentTarget)},aqui?'Ya estás en esta rama':'Traer a mi carpeta'),...(d?.cabeza?(d.mio?['comentar']:['aprobar','cambios','comentar']).map(a=>h('button',{className:'borde',onclick:()=>responderPr(G.proyecto,G.sel,d.cabeza,a)},RESPUESTAS[a][0])):[])):null),
    h('div',{className:'vistas mini vistas-pr'},...vistas.map(([v,x,k])=>h('button',{'aria-pressed':G.vista===v,onclick:()=>{G.vista=v;pintarPRs()}},x,k?h('small',{},k):null,v==='pruebas'?signo(conjunto(p.pruebas)):null))),h('div',{className:'detalle-pr diff'},...cuerpo))]}
/* Responder un PR: siempre lo envía la persona, y queda atado al commit que vio */
const RESPUESTAS={aprobar:['Aprobar','Aprobar el PR','Aprobaste'],cambios:['Pedir cambios','Pedir cambios en el PR','Pediste cambios'],comentar:['Comentar','Comentar el PR','Comentaste']},respondidos={};
function responderPr(repo,numero,cabeza,accion,texto=''){const d=$('nuevo-pr'),[boton,titulo,hecho]=RESPUESTAS[accion],libre=accion==='aprobar';let enviando=false;d.oncancel=e=>{if(enviando)e.preventDefault()};
  const cuerpo=h('textarea',{value:texto,required:!libre,maxLength:60000}),falla=h('p',{className:'peligro',role:'alert',hidden:true}),enviar=h('button',{className:'blanco'},boton),cancelar=h('button',{type:'button',onclick:()=>d.close()},'Cancelar');
  d.replaceChildren(h('form',{onsubmit:async e=>{e.preventDefault();if(enviando)return;enviando=enviar.disabled=cancelar.disabled=true;enviar.textContent='Enviando';falla.hidden=true;
      try{await invoke('responder_pr',{proyecto:repo,numero,accion,cuerpo:cuerpo.value,cabeza});respondidos[repo+'|'+numero+'|'+cabeza]=hecho;d.close();delete G.listas[repo+'|false'];delete G.detalles[repo+'|'+numero];hiloFirma='';hilo();if(proyecto===repo)verPr(numero)}
      catch(x){falla.textContent=x?.texto||String(x);falla.hidden=false}finally{enviando=enviar.disabled=cancelar.disabled=false;enviar.textContent=boton}}},
    h('h2',{id:'nuevo-pr-titulo'},`${titulo} #${numero}`),h('p',{className:'tenue'},'Se publicará en GitHub con tu cuenta. Lo verá cualquiera que pueda ver el repositorio.'),
    texto?h('p',{className:'tenue'},'Este texto lo escribió tu equipo. Revísalo antes de enviarlo.'):null,campo('pr-r',libre?'Mensaje (opcional)':'Mensaje',cuerpo),falla,h('div',{className:'acciones'},enviar,h('span',{className:'hueco'},''),cancelar)));d.showModal();cuerpo.focus()}
// Bajo la respuesta del Director, cuando el equipo revisó un PR. Lo que pidieron corregir queda como borrador.
function respuestasPr(m,i){const desde=m.mensajes.slice(0,i).findLastIndex(x=>x.rol==='yo'),marca='**Pido cambios**',pedido=m.mensajes.slice(desde+1,i).filter(x=>x.texto.startsWith(marca)).map(x=>x.texto.slice(marca.length).trim()).join('\n\n');
  return m.mensajes[i].prs.map(p=>{const ya=respondidos[m.repo+'|'+p.numero+'|'+p.cabeza];return h('div',{className:'responder-pr'},h('span',{},`PR #${p.numero}`),
    ...(ya?[h('span',{className:'tenue'},ya)]:['aprobar','cambios'].map(a=>h('button',{className:'borde',onclick:()=>responderPr(m.repo,p.numero,p.cabeza,a,a==='cambios'?pedido:'')},RESPUESTAS[a][0]))),h('button',{onclick:()=>verPr(p.numero)},'Ver PR'))})}
async function traerPr(b){const p=G.proyecto,numero=G.sel;b.disabled=true;b.textContent='Trayendo';try{await invoke('traer_pr',{proyecto:p,numero});await leerRepo(p);if(seVe('archivos'))recargarArchivos()}catch(e){error(e?.texto||e)}finally{pintarPRs()}}
function pintarPRs(){const e=$('p-prs');if(!seVe('prs'))return;const f=G.falla,sobre=document.activeElement?.closest?.('#p-prs'),foco=sobre&&(document.activeElement.dataset.pr?`[data-pr="${document.activeElement.dataset.pr}"]`:document.activeElement.ariaLabel&&`[aria-label="${CSS.escape(document.activeElement.ariaLabel)}"]`),antes=e.querySelector('[data-baja]'),baja=[antes?.dataset.baja,antes?.scrollTop];
  const hay=G.sel?G.detalles[clavePr()]:G.listas[claveLista()];
  e.replaceChildren(...(!proyecto?[]:G.entrando||f&&(f.tipo!=='otra'||!hay)?[...(G.sel&&!G.entrando?[detallePr()[0]]:[]),avisoGithub(f)]:[f?h('p',{className:'choca',role:'alert'},f.texto):null,...(G.sel?detallePr():listaPRs())].filter(Boolean)));
  const ahora=e.querySelector('[data-baja]');if(ahora&&ahora.dataset.baja===baja[0])ahora.scrollTop=baja[1];if(foco)e.querySelector(foco)?.focus({preventScroll:true})}

/* Crear un PR desde un chat */
const publicable=m=>m.guardado&&!m.hay_cambios&&m.estado!=='viva'&&(m.pr||repos[m.repo]?.github);
function entregaPr(m){const id=m.id;return[h('span',{},m.pr?`PR #${m.pr}`:'Cambios en su rama'),h('span',{className:'tenue rama-pr',title:m.rama},m.pr&&!m.subido?'Hay cambios sin subir':m.rama),h('span',{className:'hueco'}),
  m.pr&&!m.subido?h('button',{className:'blanco',title:'Sube los commits nuevos de la rama a GitHub',onclick:async e=>{const b=e.currentTarget;b.disabled=true;b.textContent='Subiendo';try{await invoke('subir_pr',{id});delete G.detalles[m.repo+'|'+m.pr]}catch(x){fallaGithub(x)}finally{componer()}}},'Subir al PR'):null,
  m.pr?h('button',{className:m.subido?'borde':'',onclick:()=>verPr(m.pr)},'Ver PR'):h('button',{className:'blanco',onclick:e=>prepararPr(m,e.currentTarget)},'Crear PR')].filter(Boolean)}
// Si falta gh o la sesión, el panel de PRs explica cómo seguir.
function fallaGithub(e){if(!['falta','sesion','sin_repo'].includes(e?.tipo))return error(e?.texto||e?.message||e);if(G.proyecto!==proyecto)cambiarGithub();G.sel=null;G.falla=e;mostrar('prs');pintarPRs()}
async function prepararPr(m,b){b.disabled=true;b.textContent='Consultando';let l;try{l=await invoke('prs',{proyecto:m.repo,cerrados:false})}catch(e){return fallaGithub(e)}finally{componer()}
  if(chat()?.id!==m.id)return;const d=$('nuevo-pr'),r=repos[m.repo],ramas=[...new Set([l.base,...(r?.ramas||[]).map(x=>x.nombre).filter(n=>!n.startsWith('nexoade/'))])],ultimo=m.mensajes.findLast(s=>['editor','junior'].includes(rolDe(m,s.rol)?.tipo))?.texto||'';
  const titulo=h('input',{required:true,maxLength:200,value:m.objetivo.split('\n')[0].slice(0,72)}),cuerpo=h('textarea',{value:ultimo.slice(0,8000)}),base=h('select',{},...ramas.map(x=>h('option',{value:x},x))),borrador=h('input',{type:'checkbox'}),falla=h('p',{className:'peligro',role:'alert',hidden:true}),crear=h('button',{className:'blanco'},'Crear PR'),cancelar=h('button',{type:'button',onclick:()=>d.close()},'Cancelar');
  let subiendo=false;d.oncancel=e=>{if(subiendo)e.preventDefault()};
  d.replaceChildren(h('form',{onsubmit:async e=>{e.preventDefault();if(subiendo)return;subiendo=crear.disabled=cancelar.disabled=true;crear.textContent='Creando';falla.hidden=true;
      try{const n=await invoke('crear_pr',{id:m.id,titulo:titulo.value,cuerpo:cuerpo.value,base:base.value,borrador:borrador.checked});d.close();delete G.listas[m.repo+'|false'];if(proyecto===m.repo)verPr(n)}catch(x){falla.textContent=x?.texto||String(x);falla.hidden=false}finally{subiendo=crear.disabled=cancelar.disabled=false;crear.textContent='Crear PR'}}},
    h('h2',{id:'nuevo-pr-titulo'},'Crear un PR'),h('p',{className:l.publico?'choca':'tenue'},`Se subirá la rama ${m.rama} a ${l.repo}. `,l.publico?'Es un repositorio público: cualquiera podrá ver el código, el título y la descripción.':'Es un repositorio privado: lo verá quien tenga acceso.'),
    r?.delante?h('p',{className:'tenue'},`Tu rama ${r.actual} tiene ${r.delante} ${r.delante===1?'commit':'commits'} sin subir. Si este chat partió de ahí, también irán en el PR.`):null,
    campo('pr-t','Título',titulo),campo('pr-c','Descripción',cuerpo),campo('pr-b','Rama de destino',base),h('label',{className:'opcion'},borrador,h('span',{},'Crear como borrador')),falla,h('div',{className:'acciones'},crear,h('span',{className:'hueco'}),cancelar)));d.showModal();titulo.focus()}
