/* Mosaicos: cada panel ocupa un lugar que la persona puede mover, agrandar u ocultar.
   Hay una distribución por forma de ventana (ancha, alta o chica) y se elige sola.
   Un nodo es una hoja {v:[paneles],a:activo,c:cerrada} o una división {d:'fila'|'col',h:[nodos],t:[tamaños]}. */
const PIEZAS={chat:['Chat',310,240],chats:['Historial',160,110],agentes:['Agentes',230,120],archivos:['Archivos',230,140],cambios:['Cambios',230,120],arbol:['Árbol',230,140],prs:['PRs',230,140],terminal:['Terminal',300,130]};
const CABEZA=45,APOYO=['agentes','archivos','cambios','arbol','prs','terminal'],FORMAS={ancha:'Horizontal',alta:'Vertical',chica:'Una a la vez'};
const hoja=(...v)=>({v,a:v[0]}),division=d=>(...x)=>({d,h:x.map(p=>p[0]),t:x.map(p=>p[1])}),fila=division('fila'),col=division('col');
const MODELOS={
  ancha:{'Clásica':()=>fila([hoja('chats'),16],[hoja('chat'),46],[hoja(...APOYO),38]),
    'Mosaico':()=>fila([col([hoja('chats'),45],[hoja('archivos'),55]),22],[hoja('chat'),43],[col([hoja('agentes'),50],[hoja('cambios','arbol','prs','terminal'),50]),35]),
    'Código al centro':()=>fila([hoja('archivos','chats'),20],[hoja('cambios','arbol','prs','terminal'),42],[col([hoja('chat'),62],[hoja('agentes'),38]),38])},
  alta:{'Clásica':()=>col([fila([hoja('chats'),26],[hoja('chat'),74]),62],[hoja(...APOYO),38]),
    'Mosaico':()=>col([hoja('chat'),48],[fila([hoja('agentes','chats'),50],[hoja('archivos'),50]),27],[hoja('cambios','arbol','prs','terminal'),25]),
    'Chat abajo':()=>col([hoja('cambios','archivos','agentes','arbol','prs','terminal'),42],[fila([hoja('chats'),26],[hoja('chat'),74]),58])},
  chica:{'Una a la vez':()=>hoja('chat','chats',...APOYO),'En dos partes':()=>col([hoja('chat','chats'),58],[hoja(...APOYO),42])}};

/* Árbol: funciones sin interfaz */
const hojas=n=>n.v?[n]:n.h.flatMap(hojas);
const hojaDe=(n,v)=>hojas(n).find(x=>x.v.includes(v));
function valido(n){try{const ver=n=>n.v?n.v.length&&n.v.includes(n.a):['fila','col'].includes(n.d)&&n.h.length>1&&n.t.length===n.h.length&&n.t.every(x=>x>0&&isFinite(x))&&n.h.every(ver);
  return!!ver(n)&&hojas(n).flatMap(x=>x.v).sort().join()===Object.keys(PIEZAS).sort().join()}catch{return false}}
// Quita hojas vacías y divisiones de más, conservando las proporciones.
function ordenar(n){if(n.v)return n.v.length?n:null;const h=[],t=[],suma=n.t.reduce((a,b)=>a+b,0);
  n.h.forEach((x,i)=>{const y=ordenar(x),p=n.t[i]/suma*100;if(!y)return;if(y.d===n.d){const s=y.t.reduce((a,b)=>a+b,0);y.h.forEach((z,j)=>{h.push(z);t.push(p*y.t[j]/s)})}else{h.push(y);t.push(p)}});
  return!h.length?null:h.length===1?h[0]:Object.assign(n,{h,t})}
// Lleva un panel junto a otro ('izq','der','arriba','abajo'), a sus pestañas ('centro') o, sin destino, al borde de la ventana.
function mover(raiz,v,destino,zona){const de=hojaDe(raiz,v);if(de===destino&&(de.v.length===1||zona==='centro')||!destino&&de===raiz&&de.v.length===1)return raiz;
  de.v=de.v.filter(x=>x!==v);if(de.a===v)de.a=de.v[0];
  if(zona==='centro'){destino.v.push(v);destino.a=v;return ordenar(raiz)}
  const nueva=hoja(v),antes=zona==='izq'||zona==='arriba',d=zona==='izq'||zona==='der'?'fila':'col',junto=(n,p)=>({d,h:antes?[nueva,n]:[n,nueva],t:antes?[p,100-p]:[100-p,p]});
  if(!destino)return ordenar(junto(raiz,30));
  const poner=n=>n===destino?junto(n,50):n.v?n:Object.assign(n,{h:n.h.map(poner)});return ordenar(poner(raiz))}
const aLaVista=(n,oc)=>n.c?[]:n.v.filter(v=>!oc.includes(v));
const conCabeza=vs=>vs.length>1||APOYO.includes(vs[0]);
// Solo lo que se ve; cada división recuerda la posición original de sus partes para poder cambiar su tamaño.
function podar(n,oc){if(n.v){const vs=aLaVista(n,oc);return vs.length?{n,vs}:null}const h=n.h.map((x,i)=>[podar(x,oc),i]).filter(p=>p[0]);return!h.length?null:h.length===1?h[0][0]:{n,h:h.map(p=>p[0]),i:h.map(p=>p[1])}}
function minimo(p){if(p.vs)return[Math.max(...p.vs.map(v=>PIEZAS[v][1])),Math.max(...p.vs.map(v=>PIEZAS[v][2]))+(conCabeza(p.vs)?CABEZA:0)];
  const m=p.h.map(minimo),f=p.n.d==='fila',s=i=>m.reduce((a,x)=>a+x[i],0),x=i=>Math.max(...m.map(y=>y[i]));return f?[s(0),x(1)]:[x(0),s(1)]}
// Reparte el espacio según las proporciones sin dejar a nadie bajo su mínimo, mientras quepan.
function repartir(total,pesos,min){const sm=min.reduce((a,b)=>a+b,0);if(sm>=total)return min.map(x=>x/sm*total);
  const fijo=new Set;for(;;){const libre=total-[...fijo].reduce((a,i)=>a+min[i],0),s=pesos.reduce((a,x,i)=>fijo.has(i)?a:a+x,0),r=pesos.map((x,i)=>fijo.has(i)?min[i]:x/s*libre),bajo=r.findIndex((x,i)=>!fijo.has(i)&&x<min[i]-.01);if(bajo<0)return r;fijo.add(bajo)}}
function colocar(p,x,y,w,hh,sal={hojas:[],asas:[]},libre=false){if(p.vs){sal.hojas.push({n:p.n,vs:p.vs,x,y,w,h:hh});return sal}
  const f=p.n.d==='fila',min=p.h.map(q=>libre?0:minimo(q)[f?0:1]),r=repartir(f?w:hh,p.i.map(i=>p.n.t[i]),min);let o=0;
  p.h.forEach((q,k)=>{if(k)sal.asas.push({p,k,f,r,min,x:f?x+o:x,y:f?y:y+o,largo:f?hh:w});colocar(q,f?x+o:x,f?y:y+o,f?r[k]:w,f?hh:r[k],sal,libre);o+=r[k]});return sal}

/* Estado */
let forma=null,dist=null,activas=new Set,puestas=[],acomodando=false;
function cargarDist(){const g=pref('distribucion')||{},ini=[...(pref('lado')===false?['chats']:[]),...(pref('panel')===false?APOYO:[])];dist={modo:FORMAS[g.modo]?g.modo:'auto'};
  // Las distribuciones guardadas antes de que existieran PRs, Terminal y Árbol los reciben junto a Cambios.
  const alDia=n=>{try{if(!hojaDe(n,'prs'))hojaDe(n,'cambios').v.push('prs');if(!hojaDe(n,'terminal'))hojaDe(n,'prs').v.push('terminal');if(!hojaDe(n,'arbol')){const v=hojaDe(n,'prs').v;v.splice(v.indexOf('prs'),0,'arbol')}}catch{}return n};
  for(const f in FORMAS)dist[f]=valido(alDia(g[f]?.n))?{n:g[f].n,o:(g[f].o||[]).filter(v=>PIEZAS[v]&&v!=='chat')}:{n:Object.values(MODELOS[f])[0](),o:f==='chica'?[]:[...ini]}}
const guardarDist=()=>pref('distribucion',dist);
// En el chat general no hay archivos, cambios, commits ni PRs que mostrar.
const deApoyo=()=>!proyecto?APOYO:esGeneral(proyecto)?['archivos','cambios','arbol','prs']:[];
const podada=f=>podar(dist[f].n,[...dist[f].o,...deApoyo()]);
function elegirForma(w,hh){if(dist.modo!=='auto')return dist.modo;
  const cabe=f=>{const[a,b]=minimo(podada(f));return a<=w&&b<=hh},r=w/hh,base=r>1.2?'ancha':r<1.05?'alta':forma==='ancha'?'ancha':'alta';
  return w<560?'chica':cabe(base)?base:base==='ancha'&&cabe('alta')?'alta':'chica'}
const seVe=v=>activas.has(v);

/* Interfaz */
const EL={chats:$('lado'),chat:document.querySelector('main'),agentes:$('p-agentes'),archivos:$('p-archivos'),cambios:$('p-cambios'),arbol:$('p-arbol'),prs:$('p-prs'),terminal:$('p-terminal')},cabezasEl=[],asasEl=[];
const situar=(e,x,y,w,hh)=>Object.assign(e.style,{left:x+'px',top:y+'px',width:w+'px',height:hh+'px'});
// Los elementos se reutilizan: si se crearan de nuevo, se perdería el arrastre o el clic a medias.
function reserva(lista,i,crear){if(!lista[i]){lista[i]=crear(i);$('cuerpo').append(lista[i])}lista[i].hidden=false;return lista[i]}
function acomodar(){const c=$('cuerpo'),w=c.clientWidth,hh=c.clientHeight;if(!w||!hh)return;forma=elegirForma(w,hh);
  const{hojas:hs,asas}=colocar(podada(forma),0,0,w,hh);puestas=hs;activas=new Set;
  hs.forEach((q,i)=>{const act=q.vs.includes(q.n.a)?q.n.a:q.vs[0],alto=conCabeza(q.vs)?CABEZA:0;activas.add(act);situar(EL[act],q.x,q.y+alto,q.w,q.h-alto);q.act=act});
  for(const v in EL)EL[v].classList.toggle('fuera',!activas.has(v));cabezas();
  asas.forEach((a,i)=>{const e=reserva(asasEl,i,crearAsa);e.a=a;e.className='asa '+(a.f?'fila':'col');e.setAttribute('aria-orientation',a.f?'vertical':'horizontal');e.setAttribute('aria-valuenow',Math.round(a.r[a.k-1]/(a.r[a.k-1]+a.r[a.k])*100));a.f?situar(e,a.x-4,a.y,9,a.largo):situar(e,a.x,a.y-4,a.largo,9)});
  asasEl.slice(asas.length).forEach(e=>e.hidden=true);if(acomodando)pintarAcomodo()}
function cabezas(){let i=0;for(const q of puestas){if(!conCabeza(q.vs))continue;const e=reserva(cabezasEl,i++,()=>h('div',{className:'vistas cabeza',role:'tablist'})),n=q.vs.includes('cambios')&&chat()?diffs[chat().id]?.archivos||0:0,k=q.vs+'|'+q.act+'|'+n;situar(e,q.x,q.y,q.w,CABEZA);
    if(e.dataset.k!==k){const foco=e.contains(document.activeElement);e.dataset.k=k;e.replaceChildren(...q.vs.map(v=>h('button',{role:'tab','aria-selected':v===q.act,'data-v':v},PIEZAS[v][0],v==='cambios'&&n?h('small',{},n):null)));const act=e.querySelector('[aria-selected=true]');if(foco)act.focus();if(act)e.scrollLeft=Math.max(0,act.offsetLeft+act.offsetWidth/2-e.clientWidth/2)}
    e.onclick=ev=>{const v=ev.target.closest('[data-v]')?.dataset.v;if(v)mostrar(v)}}
  cabezasEl.slice(i).forEach(e=>e.hidden=true)}
function aplicar(){guardarDist();acomodar();lado();panel()}
function crearAsa(){const e=h('div',{className:'asa',role:'separator',tabIndex:0,'aria-label':'Tamaño de los paneles'});
  // Las proporciones pasan a píxeles para que solo cambien los dos paneles vecinos.
  const empezar=()=>{const{p,k,r,min}=e.a,t=p.n.t,s=p.i.reduce((a,i)=>a+t[i],0),esc=r.reduce((a,b)=>a+b,0)/s;t.forEach((x,i)=>t[i]=x*esc);p.i.forEach((i,j)=>t[i]=r[j]);const A=p.i[k-1],B=p.i[k],ini=r[k-1],tot=ini+r[k],a=min[k-1],b=min[k];
    return d=>{if(a+b>=tot)return;t[A]=Math.min(Math.max(ini+d,a),tot-b);t[B]=tot-t[A];acomodar()}};
  e.onpointerdown=ev=>{if(ev.button)return;const fn=empezar(),f=e.a.f,o=f?ev.clientX:ev.clientY;e.setPointerCapture(ev.pointerId);e.onpointermove=m=>fn((f?m.clientX:m.clientY)-o)};
  e.onpointerup=e.onpointercancel=()=>{if(e.onpointermove){e.onpointermove=null;guardarDist()}};
  e.onkeydown=ev=>{const d=(e.a.f?{ArrowLeft:-30,ArrowRight:30}:{ArrowUp:-30,ArrowDown:30})[ev.key];if(d){ev.preventDefault();empezar()(d);guardarDist()}};return e}

/* Mostrar y ocultar */
function mostrar(v){if(!forma)return;const D=dist[forma],q=hojaDe(D.n,v);delete q.c;q.a=v;D.o=D.o.filter(x=>x!==v);aplicar()}
// Si comparte pestañas con el chat o con un panel de otro grupo, le cede el lugar en vez de cerrarlo también.
function cerrarHoja(v){const D=dist[forma],q=hojaDe(D.n,v),otro=q.v.includes('chat')?'chat':aLaVista(q,D.o).find(x=>APOYO.includes(x)!==APOYO.includes(v));if(otro)q.a=otro;else q.c=true}
function alternar(v){if(!forma||!proyecto&&APOYO.includes(v))return;if(!seVe(v))return mostrar(v);cerrarHoja(v);aplicar()}
// Los paneles de apoyo se guardan y vuelven juntos.
function alternarApoyo(){if(!forma||!proyecto)return;const D=dist[forma];if(APOYO.some(seVe)){APOYO.forEach(cerrarHoja);return aplicar()}
  const qs=[...new Set(APOYO.map(v=>hojaDe(D.n,v)))];qs.forEach(q=>delete q.c);if(APOYO.every(v=>D.o.includes(v)))D.o=D.o.filter(v=>!APOYO.includes(v));
  acomodar();if(!APOYO.some(seVe))return mostrar(APOYO.find(v=>!D.o.includes(v)));aplicar()}

/* Menú de distribución */
const miniatura=n=>{const e=h('span',{className:'mini-dist '+forma,'aria-hidden':'true'});for(const q of colocar(podar(n,[]),0,0,100,100,undefined,true).hojas)e.append(h('i',{className:q.vs.includes('chat')?'chat':'',style:`left:${q.x}%;top:${q.y}%;width:${q.w}%;height:${q.h}%`}));return e};
function menuDistribucion(){const D=dist[forma],otra=f=>()=>{f();aplicar();menuDistribucion()},firma=n=>JSON.stringify(n,(k,x)=>k==='t'||k==='a'||k==='c'?undefined:x);
  abrirMenu($('distribuir'),'distribucion',[
    h('strong',{},'Forma de la ventana'),h('div',{className:'opciones'},...[['auto','Automática'],...Object.entries(FORMAS)].map(([k,t])=>h('button',{'aria-pressed':dist.modo===k,onclick:otra(()=>dist.modo=k)},t))),
    h('p',{className:'nota'},dist.modo==='auto'?`Ahora usa ${FORMAS[forma].toLowerCase()}. Cambia sola al girar el monitor o ajustar la ventana, y recuerda cada una por separado.`:'Se mantiene así aunque cambie la ventana.'),
    h('strong',{},'Distribución'),h('div',{className:'modelos-dist'},...Object.entries(MODELOS[forma]).map(([t,f])=>h('button',{'aria-pressed':firma(f())===firma(D.n),onclick:otra(()=>Object.assign(D,{n:f(),o:[]}))},miniatura(f()),t))),
    h('strong',{},'Paneles'),h('div',{className:'opciones'},...Object.keys(PIEZAS).filter(v=>v!=='chat').map(v=>{const q=hojaDe(D.n,v),on=!q.c&&!D.o.includes(v);return h('button',{'aria-pressed':on,disabled:!proyecto&&APOYO.includes(v),onclick:otra(()=>{if(on)return D.o.push(v);delete q.c;q.a=v;D.o=D.o.filter(x=>x!==v)})},PIEZAS[v][0])})),
    h('button',{className:'blanco',disabled:!proyecto,onclick:()=>{$('menu').hidePopover();acomodo(true)}},'Acomodar a mano')])}

/* Acomodar a mano */
const capa=h('div',{id:'acomodo'}),guia=h('div',{className:'guia',hidden:true});
function acomodo(on){acomodando=on;if(on){$('cuerpo').append(capa);pintarAcomodo();capa.querySelector('[data-v]')?.focus()}else{capa.remove();$('texto').focus()}}
function pintarAcomodo(){const foco=capa.contains(document.activeElement)?document.activeElement.dataset.v:null;
  capa.replaceChildren(...puestas.map(q=>{const e=h('div',{className:'losa'},...q.vs.map(v=>h('button',{'data-v':v,title:'Arrástralo, o usa las flechas para llevarlo a un borde'},PIEZAS[v][0])));situar(e,q.x+6,q.y+6,q.w-12,q.h-12);return e}),guia,
    h('div',{className:'ayuda'},h('span',{},'Arrastra un panel al borde de otro, o al centro para juntarlos.'),h('button',{className:'blanco',onclick:()=>acomodo(false)},'Listo')));
  if(foco)capa.querySelector(`[data-v="${foco}"]`)?.focus()}
function destinoEn(x,y){const c=$('cuerpo').getBoundingClientRect(),X=x-c.left,Y=y-c.top,W=c.width,H=c.height;if(X<0||Y<0||X>W||Y>H)return null;
  const borde=X<18?'izq':X>W-18?'der':Y<18?'arriba':Y>H-18?'abajo':null,caja=(z,x,y,w,hh,p)=>z==='izq'?[x,y,w*p,hh]:z==='der'?[x+w*(1-p),y,w*p,hh]:z==='arriba'?[x,y,w,hh*p]:z==='abajo'?[x,y+hh*(1-p),w,hh*p]:[x,y,w,hh];
  if(borde)return{n:null,zona:borde,caja:caja(borde,0,0,W,H,.3)};
  const q=puestas.find(q=>X>=q.x&&X<=q.x+q.w&&Y>=q.y&&Y<=q.y+q.h);if(!q)return null;const a=(X-q.x)/q.w,b=(Y-q.y)/q.h,l=[['izq',a],['der',1-a],['arriba',b],['abajo',1-b]].sort((m,n)=>m[1]-n[1])[0],zona=l[1]<.28?l[0]:'centro';
  return{n:q.n,zona,caja:caja(zona,q.x,q.y,q.w,q.h,.5)}}
function soltar(v,d){dist[forma].n=mover(dist[forma].n,v,d.n,d.zona);aplicar()}
capa.onpointerdown=ev=>{const b=ev.target.closest('[data-v]');if(!b||ev.button)return;ev.preventDefault();b.focus();const v=b.dataset.v,x0=ev.clientX,y0=ev.clientY;let d=null,mueve=false;b.setPointerCapture(ev.pointerId);
  b.onpointermove=m=>{const dx=m.clientX-x0,dy=m.clientY-y0;if(!mueve&&Math.hypot(dx,dy)<6)return;mueve=true;b.classList.add('lleva');b.style.transform=`translate(${dx}px,${dy}px)`;d=destinoEn(m.clientX,m.clientY);const de=hojaDe(dist[forma].n,v);if(d?.n===de&&(de.v.length===1||d.zona==='centro'))d=null;guia.hidden=!d;if(d)situar(guia,...d.caja)};
  const fin=ok=>{b.onpointermove=b.onpointerup=b.onpointercancel=null;b.classList.remove('lleva');b.style.transform='';guia.hidden=true;if(ok&&d)soltar(v,d)};b.onpointerup=()=>fin(true);b.onpointercancel=()=>fin(false)};
capa.onkeydown=ev=>{const v=ev.target.closest('[data-v]')?.dataset.v,z={ArrowLeft:'izq',ArrowRight:'der',ArrowUp:'arriba',ArrowDown:'abajo'}[ev.key];if(v&&z){ev.preventDefault();soltar(v,{n:null,zona:z})}};
document.addEventListener('keydown',e=>{if(acomodando&&e.key==='Escape')acomodo(false)});

function iniciarMosaicos(){cargarDist();$('distribuir').append(icono('mosaico'));$('distribuir').onclick=menuDistribucion;acomodar();
  new ResizeObserver(()=>{const antes=[...activas].join();acomodar();if([...activas].join()!==antes){lado();panel()}if($('menu').matches('.distribucion:popover-open'))menuDistribucion()}).observe($('cuerpo'))}
