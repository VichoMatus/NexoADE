// «Probar»: abre la app real desde la copia del equipo y deja en el chat cómo le fue.

const probando=new Map;
listen('probando',({payload:{id,si,orden}})=>{si?probando.set(id,orden):probando.delete(id);componer()});
function botonProbar(m){if(!m.worktree)return null;if(probando.has(m.id))return h('button',{className:'azul',title:'Se abrió con: '+probando.get(m.id),onclick:intentar(()=>invoke('cerrar_prueba',{id:m.id}))},'Cerrar la app');
  const orden=ajustes.proyectos[m.repo]?.probar?.trim();
  return h('button',{title:orden?'Abre la app con: '+orden:'Abre la app con los cambios del equipo, antes de guardarlos',onclick:()=>probarApp(m)},'Probar')}
async function probarApp(m,cambiar){const p=m.repo,guardado=ajustes.proyectos[p]?.probar?.trim(),abrirla=intentar(orden=>invoke('probar',{id:m.id,orden}));if(guardado&&!cambiar)return abrirla(guardado);
  const d=$('salida'),orden=h('input',{className:'entrada','aria-label':'Comando para abrir la app',spellcheck:false,maxLength:500,placeholder:'cargo run',value:guardado||''}),otra=h('p',{className:'nota',hidden:true}),falla=h('p',{className:'peligro',role:'alert',hidden:true});
  d.replaceChildren(h('h2',{id:'salida-titulo'},'¿Cómo se abre tu app?'),h('p',{className:'tenue'},'NexoADE la abrirá con los cambios del equipo. Úsala y ciérrala como siempre: en el chat quedarán sus errores y los procesos que no se hayan cerrado.'),orden,otra,h('p',{className:'nota'},'Se abre en tu sesión y con tus permisos, igual que desde una terminal. Puedes cambiar el comando en las opciones del proyecto.'),falla,
    h('div',{className:'acciones'},h('button',{type:'button',onclick:()=>d.close()},'Cancelar'),h('button',{type:'button',className:'blanco',onclick:async()=>{const v=orden.value.trim();if(!v)return orden.focus();try{ajustes.proyectos[p]={...base(),...ajustes.proyectos[p],probar:v};await guardarAjustes();d.close();abrirla(v)}catch(e){falla.textContent=String(e?.message||e);falla.hidden=false}}},'Abrir la app')));
  d.showModal();orden.focus();const s=await invoke('prueba_sugerida',{proyecto:p}).catch(()=>null);if(s&&!orden.value)orden.value=s;else if(s&&s!==orden.value){otra.hidden=false;otra.append('Según los archivos del proyecto, podría ser ',h('button',{type:'button',className:'enlace',onclick:()=>{orden.value=s;otra.hidden=true;orden.focus()}},s))}}
