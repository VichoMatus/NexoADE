// Avisa cuando el equipo termina: un sonido propio y, si estás en otra ventana, una notificación.

const avisos=()=>({sonido:true,notificacion:true,...pref('avisos')}),detenidos=new Set;
let ultimoSonido=0;
// Varios chats pueden terminar juntos: basta con un sonido.
function sonarFin(atencion){const t=performance.now();if(t-ultimoSonido<1500)return;ultimoSonido=t;invoke('sonar',{atencion}).catch(console.error)}
function avisarFin(antes,m){if(antes?.estado!=='viva'||m.estado==='viva')return;if(detenidos.delete(m.id))return;
  const u=m.mensajes.at(-1),espera=u?.sin_commit||u?.entrevista?.preguntas?.length||m.mensajes.slice(m.mensajes.findLastIndex(x=>x.rol==='yo')+1).some(x=>x.acceso?.length),falla=m.estado==='error',a=avisos();
  if(a.sonido)sonarFin(!!(falla||espera));
  if(a.notificacion&&!document.hasFocus())invoke('notificar',{id:m.id,titulo:falla?'El equipo se detuvo por un problema':espera?'El equipo espera tu respuesta':m.observaciones?'El equipo terminó, con observaciones':'El equipo terminó',texto:`${m.objetivo.split('\n')[0].slice(0,120)}\n${nombreDe(m.repo)}`}).catch(console.error)}
function ajustesAvisos(){const falla=h('p',{className:'peligro',role:'alert',hidden:true}),probar=f=>()=>{falla.hidden=true;f().catch(e=>{falla.textContent=String(e?.message||e);falla.hidden=false})};
  const fila=(k,t,nota,texto,f)=>h('div',{className:'aviso-fila'},h('label',{className:'opcion'},h('input',{type:'checkbox',checked:avisos()[k],onchange:e=>pref('avisos',{...avisos(),[k]:e.target.checked})}),h('span',{},h('strong',{},t),h('span',{className:'tenue'},nota))),h('button',{type:'button',className:'borde',onclick:probar(f)},texto));
  return h('fieldset',{className:'seccion'},h('legend',{},'Cuando el equipo termina'),fila('sonido','Sonido de NexoADE','Cambia si algo espera por ti.','Escuchar',()=>invoke('sonar',{atencion:false})),fila('notificacion','Notificación','Solo si estás en otra ventana. Tócala para abrir el chat.','Probar',()=>invoke('notificar',{id:'',titulo:'El equipo terminó',texto:'Así te avisará NexoADE.'})),falla)}
