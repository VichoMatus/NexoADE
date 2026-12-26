// NexoADE en el celular: la lista de chats, la conversación y nada más.
let roles=[],respuestas={},chats=[],proyectos=[],abierto=null,vista={},desde=0,firma='',pegado=true,corte=null,mandando=false,viva=false,cambioBoton=0;
const borradores={},mirando=new Set,chat=()=>abierto,respuestasPr=()=>[],hayAcceso=()=>$('acceso').hidden;
let relojError;
function error(e){const p=$('error');p.textContent=String(e);p.hidden=false;clearTimeout(relojError);relojError=setTimeout(()=>p.hidden=true,8000)}
const intentar=f=>async(...a)=>{try{await f(...a)}catch(e){if(e?.codigo===401)return sinAcceso();error(e?.message||e)}};
function enlace(texto,url){return/^https?:\/\/[^\s]+$/i.test(url)?h('a',{className:'enlace',href:url,target:'_blank',rel:'noopener noreferrer'},linea(texto)):h('span',{className:'enlace',title:url},texto)}

/* Dónde está: #c/<chat>, #n/<proyecto> para uno nuevo, o la lista */
function leerVista(){const [t,...r]=location.hash.slice(1).split('/');let v='';try{v=decodeURIComponent(r.join('/'))}catch{}return t==='c'&&v?{id:v}:t==='n'&&v?{proyecto:v}:{}}
const claveVista=()=>vista.id||vista.proyecto||'';
function ir(){if(!hayAcceso())return;borradores[claveVista()]=$('texto').value;vista=leerVista();if(abierto?.id!==vista.id)abierto=null;firma='';pegado=true;$('error').hidden=true;$('texto').value=borradores[claveVista()]||'';$('menu').matches(':popover-open')&&$('menu').hidePopover();pintar();medir();seguirYa()}
addEventListener('hashchange',ir);

/* Se mantiene al día con una sola pregunta que el computador responde cuando algo cambia */
function seguirYa(){desde=0;corte?.abort()}
async function seguir(){for(;;){corte=new AbortController;const pedida=vista.id??null;
  try{const r=await invoke('esperar',{desde,abierto:pedida},corte.signal);$('corte').hidden=true;desde=r.n;if(r.chats){chats=r.chats.sort((a,b)=>b.actualizada-a.actualizada);proyectos=r.proyectos;
      if(pedida===(vista.id??null)){if(pedida&&!r.abierto){location.hash='';continue}if(r.abierto){abierto=r.abierto;abierto.recibida=performance.now();roles=abierto.roles}}pintar()}}
  catch(e){if(e.name==='AbortError')continue;if(e.codigo===401)return sinAcceso();$('corte').textContent='Sin conexión con tu computador. Reintentando.';$('corte').hidden=false;desde=0;await new Promise(r=>setTimeout(r,2000))}}}
// Al bloquear el celular la conexión se corta sin avisar.
document.addEventListener('visibilitychange',()=>{if(!document.hidden&&hayAcceso())seguirYa()});

function pintar(){const enChat=!!claveVista();$('inicio').hidden=enChat;$('charla').hidden=!enChat;$('pie').hidden=false;$('nuevo').hidden=enChat||!proyectos.length;$('componer').hidden=!enChat;$('volver').hidden=!enChat;$('marca').classList.toggle('late',chats.some(c=>c.estado==='viva'));$('marca').hidden=enChat;
  const p=vista.proyecto||abierto?.repo||chats.find(c=>c.id===vista.id)?.repo;$('titulo').textContent=vista.id?abierto?.objetivo||chats.find(c=>c.id===vista.id)?.objetivo||'':enChat?'Chat nuevo':'NexoADE';$('donde').hidden=!enChat;$('donde').textContent=p?nombreDe(p):'';enChat?hilo():inicio();componer()}
function fila(c){const estado=c.estado==='viva'?(c.vivos.length?c.vivos.map(v=>v.nombre).join(' y ')+(c.vivos.length>1?' trabajando':' trabajando'):'Trabajando'):c.estado==='error'?'Necesita atención':c.pide?'Pide permiso':c.hay_cambios?'Hay cambios por guardar':null,color=c.estado==='viva'?c.vivos[0]?.color||'azul':c.estado==='error'?'coral':'ambar';
  return h('a',{className:'chat',href:'#c/'+encodeURIComponent(c.id)},h('span',{className:'que'},c.objetivo),h('time',{},hace(c.actualizada)),estado?h('span',{className:'como',c:color},h('span',{className:'punto'+(c.estado==='viva'?' late':'')}),estado):null)}
function inicio(){const e=$('inicio'),grupos=[...new Set([...chats.map(c=>c.repo),...proyectos])],y=e.scrollTop;
  e.replaceChildren(...(grupos.length?grupos.map(p=>{const cs=chats.filter(c=>c.repo===p);return h('section',{className:'grupo'},h('h2',{},h('span',{className:'sigla',c:colorDe(p)},siglas(p)),nombreDe(p)),...(cs.length?cs.map(fila):[h('p',{className:'tenue'},'Aún no hay chats en este proyecto.')]))}):[h('p',{className:'vacio-cel'},desde?'Abre un proyecto en tu computador y aparecerá aquí.':'Cargando tus chats')]));e.scrollTop=y}

function trabajando(m){return vivas(m).map(n=>{const r=rolDe(m,n.rol),k=m.id+n.rol,xs=m.acciones.filter(a=>a.rol===n.rol&&a.t>=n.inicio).slice(-8),ult=xs.at(-1)?.texto.split('\n')[0].replaceAll('`','')||n.texto;
  const d=h('details',{className:'obra',c:r.color,open:mirando.has(k),ontoggle:()=>d.open?mirando.add(k):mirando.delete(k)},h('summary',{},h('span',{className:'punto late'}),h('strong',{},r.nombre),h('time',{'data-inicio':n.inicio},reloj(Math.max(0,ahora(m)-n.inicio))),h('span',{className:'ultima'},ult)),h('ol',{},...xs.map(a=>h('li',{},linea(a.texto)))));return d})}
function hilo(){const e=$('hilo');if(vista.proyecto){e.replaceChildren(h('p',{className:'vacio-cel'},'¿Qué construimos en ',h('strong',{},nombreDe(vista.proyecto)),'?'));return}
  const m=abierto;if(!m){e.replaceChildren(h('p',{className:'vacio-cel'},'Abriendo el chat'));return}
  const f=[m.id,m.mensajes.length,m.estado].join();if(f!==firma){firma=f;e.replaceChildren(...m.mensajes.map((s,i)=>mensaje(m,s,i)),h('div',{id:'obras','aria-live':'off'}))}
  $('obras').replaceChildren(...trabajando(m));bajar()}
const rueda=$('charla');rueda.onscroll=()=>pegado=rueda.scrollHeight-rueda.scrollTop-rueda.clientHeight<80;
const bajar=()=>{if(pegado)rueda.scrollTop=rueda.scrollHeight};new ResizeObserver(bajar).observe(rueda);
setInterval(()=>{if(abierto?.estado==='viva')for(const t of document.querySelectorAll('#obras time'))t.textContent=reloj(Math.max(0,ahora(abierto)-t.dataset.inicio))},1000);

function componer(){const v=!!vista.id&&(abierto||chats.find(c=>c.id===vista.id))?.estado==='viva',b=$('enviar');if(v!==viva||!b.firstChild){viva=v;cambioBoton=Date.now();b.replaceChildren(icono(v?'parar':'subir'));b.setAttribute('aria-label',v?'Detener al equipo':'Enviar')}
  b.disabled=mandando||!v&&!$('texto').value.trim();$('texto').placeholder=v?'El equipo está trabajando':'Pregunta algo o pide un cambio';$('cambios').hidden=!vista.id||v||!abierto?.hay_cambios}
function medir(){const t=$('texto');t.style.height='auto';t.style.height=t.scrollHeight+'px'}
ayudaAlEscribir($('texto'),true);
$('texto').oninput=()=>{medir();componer()};
$('componer').onsubmit=intentar(async e=>{e.preventDefault();if(mandando)return;
  // Un segundo toque por accidente no debe detener lo que se acaba de enviar.
  if(viva){if(Date.now()-cambioBoton>900)await invoke('detener',{id:vista.id});return}
  const texto=$('texto').value.trim(),k=claveVista();if(!texto)return;mandando=true;componer();
  try{const id=await invoke('enviar',{id:vista.id,proyecto:vista.proyecto,texto,entrevista:!!abierto?.entrevista});delete borradores[k];if(claveVista()===k){$('texto').value='';medir();pegado=true;if(!vista.id){history.replaceState(null,'','#c/'+encodeURIComponent(id));ir()}else seguirYa()}}finally{mandando=false;componer()}});
$('volver').append(icono('volver'));$('volver').onclick=()=>location.hash='';
const nuevoEn=p=>location.hash='#n/'+encodeURIComponent(p);
$('nuevo').onclick=()=>{if(proyectos.length===1)return nuevoEn(proyectos[0]);const m=$('menu');m.replaceChildren(h('h2',{},'¿En qué proyecto?'),...proyectos.map(p=>h('button',{type:'button',onclick:()=>{m.hidePopover();nuevoEn(p)}},h('span',{className:'sigla',c:colorDe(p)},siglas(p)),nombreDe(p))));m.showPopover()};

/* Entrar */
function acceso(...hijos){for(const x of['inicio','charla','pie','corte'])$(x).hidden=true;$('volver').hidden=true;$('marca').hidden=false;$('marca').classList.remove('late');$('donde').hidden=true;$('titulo').textContent='NexoADE';$('acceso').hidden=false;$('acceso').replaceChildren(...hijos)}
function sinAcceso(){acceso(h('h2',{},'Conecta este celular'),h('p',{},'En tu computador, abre NexoADE y toca el ícono del celular, arriba a la derecha. Luego escanea el código QR con la cámara.'))}
async function vincular(codigo){const numero=String(10+crypto.getRandomValues(new Uint8Array(1))[0]%90),u=navigator.userAgent,nombre=/iPhone/.test(u)?'iPhone':/iPad/.test(u)?'iPad':/Android/.test(u)?'Android':'Otro equipo';
  acceso(h('h2',{},'Confirma en tu computador'),h('p',{className:'numero-cel'},numero),h('p',{},'Debe aparecer este mismo número. Si es así, toca «Permitir» allá.'));$('marca').classList.add('late');
  try{await invoke('vincular',{codigo,nombre,numero});entrar()}catch(e){acceso(h('h2',{},'No se pudo conectar'),h('p',{},e.message))}}
function entrar(){$('acceso').hidden=true;vista=leerVista();pintar();seguir()}
const codigo=location.hash.match(/^#([0-9a-f]{32})$/)?.[1];
if(codigo){history.replaceState(null,'','/');vincular(codigo)}else entrar();
