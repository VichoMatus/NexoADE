/* Árbol de commits y ramas del proyecto. Solo lee: lo que cambia algo pide un botón aparte. */
const A={proyecto:null,todas:true,cuantos:200,datos:null,falla:null,sel:null,detalle:null,leyendo:false,visto:0,rollo:0};
const TONOS=['azul','verde','lila','ambar','cian','coral'],ANCHO=14,ALTO=34,MAX_CARRILES=14;

// Asigna un carril a cada rama. Cada fila guarda sus trazos: [carril de origen, altura, carril de destino, altura, color], con alturas 0, 1 y 2.
function trazar(cs){const v=[],filas=[];let color=0;const libre=()=>{const i=v.findIndex(x=>!x);return i<0?v.length:i};
  for(const c of cs){let i=v.findIndex(x=>x?.id===c.id);const venia=i>=0;if(!venia)v[i=libre()]={id:c.id,color:color++};
    const mio=v[i].color,t=[];v.forEach((x,j)=>{if(x&&x.id!==c.id)t.push([j,0,j,2,x.color]);else if(x&&(j!==i||venia))t.push([j,0,i,1,x.color])});
    v.forEach((x,j)=>{if(x?.id===c.id)v[j]=null});
    c.padres.forEach((p,k)=>{let j=k?v.findIndex(x=>x?.id===p):i;if(!k)v[i]={id:p,color:mio};else if(j<0)v[j=libre()]={id:p,color:color++};t.push([i,1,j,2,v[j].color])});
    while(v.length&&!v.at(-1))v.pop();filas.push({i,color:mio,t,ancho:Math.max(i,...t.flatMap(x=>[x[0],x[2]]))+1})}
  return filas}
const tono=n=>`var(--c-${TONOS[n%TONOS.length]})`,enX=i=>9+i*ANCHO;
function dibujo(f,ancho,c,cabeza){const s=svgEl('svg',{class:'trazos',width:ancho,height:ALTO,viewBox:`0 0 ${ancho} ${ALTO}`,'aria-hidden':'true'}),y=[0,ALTO/2,ALTO];
  for(const[a,p,b,q,k]of f.t){const x0=enX(a),x1=enX(b),m=(y[p]+y[q])/2;s.append(svgEl('path',{d:x0===x1?`M${x0} ${y[p]}V${y[q]}`:`M${x0} ${y[p]}C${x0} ${m} ${x1} ${m} ${x1} ${y[q]}`,style:'stroke:'+tono(k),...(c.pendiente&&p===1?{'stroke-dasharray':'2 4'}:{})}))}
  const x=enX(f.i),k=tono(f.color);if(c.id===cabeza)s.append(svgEl('circle',{cx:x,cy:y[1],r:7,style:`fill:none;stroke:${k};stroke-width:1.5`}));
  s.append(svgEl('circle',{cx:x,cy:y[1],r:c.padres.length>1?3:4,style:c.pendiente?`fill:var(--fondo);stroke:${k};stroke-dasharray:2 2.5`:`fill:${k};stroke:none`}));return s}

const chatDe=rama=>suyos(A.proyecto).find(m=>m.rama===rama);
// Una rama que está igual en GitHub se muestra una sola vez.
function etiquetas(c){const locales=new Set(c.refs.filter(r=>r.tipo==='rama').map(r=>r.nombre)),igual=r=>r.tipo==='remota'&&locales.has(r.nombre.slice(r.nombre.indexOf('/')+1)),subidas=new Set(c.refs.filter(igual).map(r=>r.nombre.slice(r.nombre.indexOf('/')+1)));
  return c.refs.filter(r=>!igual(r)).sort((a,b)=>b.actual-a.actual).map(r=>({...r,subida:r.tipo==='rama'&&subidas.has(r.nombre),chat:r.tipo==='rama'?chatDe(r.nombre):null}))}
const COMO={rama:'Rama',remota:'Rama en el servidor',etiqueta:'Etiqueta'};
const fichaRef=(r,k)=>h('span',{className:'ref '+r.tipo+(r.actual?' actual':''),c:TONOS[k%TONOS.length],title:`${COMO[r.tipo]} ${r.nombre}${r.actual?', donde estás ahora':''}${r.subida?', igual que en el servidor':''}`},r.actual?icono('ok'):null,h('span',{},r.chat?nombreChat(r.chat):r.nombre));

// Lo que aún no tiene commit va arriba, unido a la rama donde quedaría.
function conPendientes(d){const xs=[];for(const m of suyos(A.proyecto))if(m.worktree&&m.hay_cambios){const punta=d.commits.find(c=>c.refs.some(r=>r.tipo==='rama'&&r.nombre===m.rama))?.id||m.base;xs.push({id:'*'+m.id,padres:[punta],pendiente:true,m,titulo:nombreChat(m),nota:'Cambios del equipo sin guardar'})}
  if(d.sin_commit&&d.cabeza)xs.unshift({id:'*mios',padres:[d.cabeza],pendiente:true,titulo:d.sin_commit===1?'1 archivo sin commit':`${d.sin_commit} archivos sin commit`,nota:'En tu carpeta'});
  return[...xs,...d.commits]}
function filaCommit(c,f,ancho){const rs=c.pendiente?[]:etiquetas(c),n=rs.slice(0,2);
  return h('button',{className:'fila-commit'+(c.pendiente?' pendiente':''),'data-commit':c.id,title:c.titulo,onclick:c.pendiente?intentar(()=>{if(c.m?.estado==='viva')throw'Espera a que el equipo termine para guardar sus cambios.';return c.m?guardarEquipo(c.m):verCommit()}):()=>abrirCommit(c.id)},
    dibujo(f,ancho,c,A.datos.cabeza),h('span',{className:'refs'},...n.map(r=>fichaRef(r,f.color)),rs.length>2?h('span',{className:'tenue',title:rs.slice(2).map(r=>r.nombre).join('\n')},'+'+(rs.length-2)):null),h('span',{className:'que'},c.titulo),h('span',{className:'quien'},c.pendiente?c.nota:c.autor),c.pendiente?null:h('time',{title:new Date(c.fecha*1000).toLocaleString('es')},hace(c.fecha*1000)))}

function listaCommits(){const d=A.datos,barra=h('div',{className:'cabeza-prs'},h('div',{className:'vistas mini'},...[[true,'Todas las ramas'],[false,'Esta rama']].map(([v,t])=>h('button',{'aria-pressed':A.todas===v,onclick:()=>{A.todas=v;A.rollo=0;A.cuantos=200;leerArbol()}},t))),h('span',{className:'hueco'}),iconoB('recargar','Actualizar',leerArbol,A.leyendo));
  if(A.falla&&!d)return[barra,h('p',{className:'nada'},A.falla)];if(!d)return[barra,h('p',{className:'nada'},'Leyendo los commits')];
  const cs=conPendientes(d);if(!cs.length)return[barra,h('p',{className:'nada'},'Este proyecto aún no tiene commits.')];
  const fs=trazar(cs),ancho=enX(Math.min(MAX_CARRILES,Math.max(...fs.map(f=>f.ancho)))-1)+9;
  return[barra,h('div',{className:'commits',onkeydown:e=>{const k={ArrowDown:'nextElementSibling',ArrowUp:'previousElementSibling'}[e.key],x=k&&e.target.closest('.fila-commit')?.[k];if(x){e.preventDefault();x.focus()}},onscroll:e=>A.rollo=e.target.scrollTop},...cs.map((c,i)=>filaCommit(c,fs[i],ancho)),
    d.mas?h('button',{className:'borde mas-commits',disabled:A.leyendo,onclick:()=>{A.cuantos+=300;leerArbol()}},'Ver más antiguos'):null)]}

function detalleCommit(){const c=A.datos?.commits.find(x=>x.id===A.sel),d=A.detalle,volver=iconoB('volver','Volver al árbol',()=>{const id=A.sel;A.sel=A.detalle=null;pintarArbol();$('p-arbol').querySelector(`[data-commit="${id}"]`)?.focus({preventScroll:true})}),corto=A.sel.slice(0,7);
  const barra=h('div',{className:'cabeza-prs'},volver,h('span',{className:'tenue repo-pr'},'Commit ',h('code',{},corto)),botonCopiar(A.sel,'Copiar el número del commit'));
  if(A.falla)return[barra,h('p',{className:'nada'},A.falla)];if(!d)return[barra,h('p',{className:'nada'},'Leyendo el commit')];
  const[titulo,...resto]=d.mensaje.split('\n'),texto=resto.join('\n').trim(),por=porArchivo(d.diff),rs=c?etiquetas(c):[],r=repos[A.proyecto],ocupada=n=>r?.ramas.find(x=>x.nombre===n)?.ocupada;
  return[barra,h('div',{className:'rollo-pr'},h('div',{className:'titulo-pr'},h('h2',{},titulo||'Sin título'),h('p',{className:'tenue'},`${d.autor}, ${new Date(d.fecha*1000).toLocaleString('es',{dateStyle:'long',timeStyle:'short'})}`),texto?h('div',{className:'mensaje-commit'},documento(texto)):null,
      rs.length?h('ul',{className:'ramas-commit'},...rs.map(x=>h('li',{},icono(x.tipo==='etiqueta'?'etiqueta':'rama'),h('span',{title:x.nombre},x.nombre,x.actual?h('small',{className:'tenue'},'Estás aquí'):x.subida?h('small',{className:'tenue'},'Igual en el servidor'):null),
        x.chat?h('button',{className:'borde',onclick:()=>irA(A.proyecto,x.chat.id)},'Abrir su chat'):null,x.tipo==='rama'&&!x.actual?h('button',{className:'borde',disabled:ocupada(x.nombre),title:ocupada(x.nombre)?'La está usando un chat':'Cambia los archivos de tu carpeta a esta rama',onclick:intentar(async()=>{const p=A.proyecto;await invoke('cambiar_rama',{proyecto:p,rama:x.nombre,crear:false});leerRepo(p);await leerArbol()})},'Cambiar a esta rama'):null))):null,
      d.padres.length?h('p',{className:'tenue'},d.padres.length>1?'Une ':'Viene de ',...d.padres.flatMap((p,i)=>[i?' y ':'',h('button',{className:'enlace',onclick:()=>abrirCommit(p)},h('code',{},p.slice(0,7)))])):null,h('p',{},h('span',{},...totales(por)))),
    h('div',{className:'detalle-pr'},d.padres.length>1?h('p',{className:'nota'},'Lo que esta unión trajo a la rama:'):null,por.size?archivosPlegados(por):h('p',{className:'tenue'},'Este commit no cambia archivos.'),d.recortado?h('p',{className:'nota'},'El cambio es muy grande y aquí se ve solo una parte.'):null))]}

function pintarArbol(){if(!seVe('arbol'))return;$('p-arbol').replaceChildren(...(A.sel?detalleCommit():listaCommits()));const e=$('p-arbol').querySelector('.commits');if(e)e.scrollTop=A.rollo}
let releer=false;
async function leerArbol(){if(A.leyendo){releer=true;return}A.leyendo=true;const p=A.proyecto;pintarArbol();
  try{const d=await invoke('arbol',{proyecto:p,todas:A.todas,cuantos:A.cuantos});if(p===A.proyecto){A.datos=d;A.falla=null;A.visto=Date.now()}}catch(e){if(p===A.proyecto){A.datos=null;A.falla=String(e?.message||e)}}
  finally{A.leyendo=false;const otra=releer||p!==A.proyecto;releer=false;otra&&A.proyecto?leerArbol():pintarArbol()}}
async function abrirCommit(id){A.sel=id;A.detalle=A.falla=null;pintarArbol();try{const d=await invoke('ver_commit',{proyecto:A.proyecto,commit:id});if(A.sel===id)A.detalle=d}catch(e){if(A.sel===id)A.falla=String(e?.message||e)}pintarArbol()}
const arbolCambio=p=>{if(p===A.proyecto){A.visto=0;if(seVe('arbol'))leerArbol()}};
// Se vuelve a leer al mostrarse y cuando un chat guarda, descarta o crea su rama.
let firmaArbol='';
function panelArbol(){if(!seVe('arbol')||!proyecto){firmaArbol='';return}const otro=A.proyecto!==proyecto;if(otro)Object.assign(A,{proyecto,datos:null,falla:null,sel:null,detalle:null,cuantos:200,rollo:0});
  const f=proyecto+suyos(proyecto).map(m=>[m.id,m.rama,m.worktree,m.hay_cambios,m.guardado,m.estado==='viva',nombreChat(m)].join()).join(';');if(f===firmaArbol)return;firmaArbol=f;leerArbol()}
addEventListener('focus',()=>{if(seVe('arbol')&&proyecto&&Date.now()-A.visto>3000)leerArbol()});
