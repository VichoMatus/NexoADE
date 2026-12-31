/* Cómo quedará un commit antes de guardarlo: título, archivos y el lugar que ocupará en la rama. */
const svgEl=(t,a,...x)=>{const e=document.createElementNS('http://www.w3.org/2000/svg',t);for(const k in a)e.setAttribute(k,a[k]);e.append(...x);return e};
// Los archivos parten cerrados, salvo que haya uno solo: el código se dibuja al abrirlos.
function archivosPlegados(por){const uno=por.size===1;return h('div',{className:'plegados diff'},...[...por].slice(0,300).map(([ruta,a])=>{const d=h('details',{},h('summary',{title:ruta},icono('lateral'),iconoArchivo(ruta),h('span',{className:'ruta'},ruta),h('span',{className:'tenue'},TIPOS[a.tipo]),h('span',{className:'suma'},'+'+a.mas),h('span',{className:'resta'},'−'+a.menos)));
    d.ontoggle=()=>{if(d.open&&d.children.length===1)d.append(lineasDiff(a.lineas))};if(uno)d.open=true;return d}),por.size>300?h('p',{className:'nota'},`Y ${por.size-300} archivos más`):null)}
// Del resumen de quien programó sirve la prosa, no el código ni los pendientes.
const enProsa=t=>t.replace(/```[\s\S]*?```/g,'').replace(/\*\*|`/g,'').split('\n').filter(l=>!/^\W*pendiente:/i.test(l)).join('\n').replace(/\n{3,}/g,'\n\n').trim();
const totales=por=>{let mas=0,menos=0;for(const a of por.values()){mas+=a.mas;menos+=a.menos}return[`${por.size} ${por.size===1?'archivo':'archivos'} `,h('span',{className:'suma'},'+'+mas),' ',h('span',{className:'resta'},'−'+menos)]};

// Con un chat guarda lo del equipo en su rama; sin él, o con `mios`, lo que la persona tiene en su carpeta.
async function verCommit({m=null,mios=false,sugerido='',boton='Guardar commit',listo}={}){
  const d=$('commit'),p=m?.repo||proyecto,equipo=m&&!mios,falla=h('p',{className:'peligro',role:'alert',hidden:true});let v,guardando=false;
  const leer=()=>invoke('previa_commit',{id:equipo?m.id:null,proyecto:p});v=await leer();if(!v.diff.trim())throw equipo?'No hay cambios para guardar.':'No tienes cambios sin commit.';
  const ultimo=equipo?m.mensajes.findLast(s=>['editor','junior'].includes(rolDe(m,s.rol)?.tipo))?.texto||'':'';
  const titulo=h('input',{required:true,maxLength:200,value:equipo?m.commit||nombreChat(m).slice(0,72):sugerido,placeholder:'Qué cambia, en una frase',oninput:()=>pintarNodo()}),cuerpo=h('textarea',{value:enProsa(ultimo).slice(0,4000),rows:5,placeholder:'Por qué hacía falta o qué conviene saber'}),cuenta=h('small',{className:'tenue'}),nodo=h('strong',{}),aparte=h('div',{className:'lugar-commit'}),lado=h('section',{'aria-label':'Archivos del commit'});
  const pintarNodo=()=>{const n=[...titulo.value.trim()].length;nodo.textContent=titulo.value.trim()||'Sin título';cuenta.textContent=n>72?`${n} letras: GitHub corta los títulos después de 72`:''};
  const pintar=()=>{const por=porArchivo(v.diff),raros=[...por.keys()].filter(r=>DELICADO.test(r)&&por.get(r).tipo!=='borrado');
    aparte.replaceChildren(svgEl('svg',{class:'mini-arbol',viewBox:'0 0 20 92','aria-hidden':'true'},svgEl('path',{d:'M10 14V'+(v.padre?92:14),class:'linea'}),svgEl('circle',{cx:10,cy:14,r:5.5,class:'nuevo'}),...(v.padre?[svgEl('circle',{cx:10,cy:68,r:4,class:'viejo'})]:[])),
      h('div',{},h('div',{},nodo,h('span',{className:'tenue'},v.rama?h('span',{className:'ref',c:'azul',title:v.rama},v.rama):'Sin rama',v.autor?' '+v.autor:'')),v.padre?h('div',{className:'tenue'},h('span',{className:'anterior'},v.padre[1]),h('span',{},'Commit anterior, ',h('code',{},v.padre[0]))):h('div',{className:'tenue'},'Será el primer commit.')));
    lado.replaceChildren(h('p',{className:'total'},...totales(por)),raros.length?h('p',{className:'peligro'},`Puede haber claves en ${raros.join(', ')}. Si no deben quedar en el historial, cancela y agrégalos a .gitignore.`):'',archivosPlegados(por),v.recortado?h('p',{className:'nota'},'El cambio es muy grande y aquí se ve solo una parte. El commit lo incluye completo.'):'');pintarNodo()};
  const guardar=h('button',{className:'blanco'},boton),cancelar=h('button',{type:'button',onclick:()=>d.close()},'Cancelar');d.oncancel=e=>{if(guardando)e.preventDefault()};
  const form=h('form',{onsubmit:async e=>{e.preventDefault();if(guardando)return;guardando=guardar.disabled=cancelar.disabled=true;guardar.textContent='Guardando';falla.hidden=true;let hecho=false;
      const x={titulo:titulo.value,cuerpo:cuerpo.value,arbol:v.arbol};
      try{await(equipo?invoke('guardar',{id:m.id,...x}):m?invoke('guardar_mios',{id:m.id,...x}):invoke('guardar_carpeta',{proyecto:p,...x}));hecho=true}
      catch(err){falla.textContent=String(err?.message||err);falla.hidden=false;try{const n=await leer();if(n.arbol!==v.arbol){v=n;pintar()}}catch{}}
      finally{guardando=guardar.disabled=cancelar.disabled=false;guardar.textContent=boton}
      if(!hecho)return;d.close();leerRepo(p);arbolCambio(p);try{await listo?.()}catch(err){error(err?.message||err)}}},
    h('div',{className:'datos-commit'},h('h2',{id:'commit-titulo'},'Así quedará el commit'),campo('co-t','Título',titulo),cuenta,campo('co-c','Descripción (opcional)',cuerpo),aparte,h('p',{className:'nota'},equipo?`Queda en la rama ${v.rama||m.rama}, solo en tu computador. Tu carpeta no cambia.`:'Queda en tu rama actual, solo en tu computador. No se sube a GitHub.')),lado,h('footer',{},falla,h('span',{className:'hueco'}),cancelar,guardar));
  pintar();d.replaceChildren(form);d.showModal();titulo.focus();titulo.select()}
