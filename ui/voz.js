// Dictado: habla y el texto aparece en el cuadro, para revisarlo antes de enviar.

const IDIOMAS=[['es','Español'],['en','Inglés'],['pt','Portugués'],['auto','Detectar solo']],MAX_DICTADO=300;
const megas=n=>Math.round(n/1e6)+' MB';
let dictado=null;
const minutos=s=>`${Math.floor(s/60)}:${String(Math.floor(s%60)).padStart(2,'0')}`;

const empezarDictado=intentar(async()=>{if(dictado||!proyecto)return;if(!(await invoke('voz_estado')).lista)return instalarVoz();if(dictado)return;
  const d=dictado={clave:clave(),proyecto,fin:false};avisoError.hidden=true;
  const barras=h('span',{className:'onda','aria-hidden':'true'},...Array.from({length:24},()=>h('i'))),tiempo=h('span',{className:'tenue'},'0:00'),dice=h('span',{role:'status'},'Te escucho');
  $('dictado').replaceChildren(h('span',{className:'punto late',c:'coral'}),dice,barras,tiempo,h('span',{className:'hueco'}),h('button',{type:'button',onclick:cancelarDictado},'Cancelar'),h('button',{type:'button',className:'blanco',onclick:terminarDictado},'Listo'));
  d.dice=dice;$('dictado').hidden=false;$('componer').classList.add('dictando');
  try{await invoke('voz_grabar')}catch(e){soltarDictado(d);throw e}
  const alturas=Array(24).fill(0);let sonido=false;
  while(dictado===d&&!d.fin){let n;try{n=await invoke('voz_nivel')}catch(e){if(dictado===d&&!d.fin){soltarDictado(d);throw e}return}
    if(dictado!==d||d.fin)return;alturas.shift();alturas.push(Math.min(1,Math.sqrt(n.volumen)*2.2));sonido||=n.volumen>.003;[...barras.children].forEach((b,i)=>b.style.height=2+alturas[i]*18+'px');tiempo.textContent=minutos(n.segundos);
    dice.textContent=!sonido&&n.segundos>3?'No se oye el micrófono':MAX_DICTADO-n.segundos<20?'Queda poco tiempo':'Te escucho';
    if(n.segundos>=MAX_DICTADO)return terminarDictado();await new Promise(r=>setTimeout(r,80))}});
function soltarDictado(d){if(dictado!==d)return;dictado=null;$('dictado').hidden=true;$('dictado').replaceChildren();$('componer').classList.remove('dictando');medirTexto();$('texto').focus()}
function cancelarDictado(){const d=dictado;if(!d||d.fin)return;soltarDictado(d);invoke('voz_cancelar').catch(console.error)}
const terminarDictado=intentar(async()=>{const d=dictado;if(!d||d.fin)return;d.fin=true;d.dice.textContent='Escribiendo lo que dijiste';$('dictado').querySelectorAll('button,.onda').forEach(e=>e.remove());
  try{const t=await invoke('voz_terminar',{idioma:pref('idioma')||'es',proyecto:esGeneral(d.proyecto)?'NexoADE':nombreDe(d.proyecto)});ponerDictado(d,t)}finally{soltarDictado(d)}});
// Donde estaba el cursor. Si la persona cambió de chat mientras tanto, queda en el borrador del que dictó.
function ponerDictado(d,t){if(clave()!==d.clave){const b=borradores[d.clave]||'';borradores[d.clave]=b+(b&&!/\s$/.test(b)?' ':'')+t;return}
  const c=$('texto'),i=c.selectionStart,j=c.selectionEnd,v=c.value;c.setRangeText((i&&!/\s/.test(v[i-1])?' ':'')+t+(v[j]&&!/[\s.,;:!?)]/.test(v[j])?' ':''),i,j,'end');c.dispatchEvent(new Event('input',{bubbles:true}))}

function instalarVoz(luego=empezarDictado){const d=$('salida'),falla=h('p',{className:'peligro',role:'alert',hidden:true}),barra=h('progress',{max:1,value:0,'aria-label':'Descarga',hidden:true}),va=h('p',{className:'nota',role:'status'});let bajando=false;
  const si=h('button',{type:'button',className:'blanco',onclick:async()=>{bajando=true;si.disabled=true;falla.hidden=true;barra.hidden=false;va.textContent='Descargando';
      const mirar=setInterval(async()=>{const e=await invoke('voz_estado').catch(()=>null);if(e&&bajando){barra.value=e.bajado/e.total;va.textContent=`${megas(e.bajado)} de ${megas(e.total)}`}},400);
      try{await invoke('voz_instalar');bajando=false;if(d.open){d.close();luego()}}catch(e){falla.textContent=String(e?.message||e);falla.hidden=false;si.disabled=false;si.textContent='Seguir';barra.hidden=true;va.textContent=''}finally{bajando=false;clearInterval(mirar)}}},'Descargar');
  d.replaceChildren(h('h2',{id:'salida-titulo'},'Habla en vez de escribir'),h('p',{className:'tenue'},'NexoADE escribe lo que dices para que lo revises antes de enviarlo. Tu voz se transcribe en este computador: no se sube a internet, no gasta tokens y la grabación se borra al terminar.'),
    h('p',{},'La primera vez hay que descargar unos 195 MB: el transcriptor, desde GitHub, y el modelo de voz Whisper, desde Hugging Face.'),barra,va,falla,h('div',{className:'acciones'},h('button',{type:'button',onclick:()=>d.close()},'Cancelar'),si));
  d.addEventListener('close',()=>{if(bajando)invoke('voz_detener')},{once:true});d.showModal()}

function ajustesVoz(){const s=h('fieldset',{className:'seccion'},h('legend',{},'Dictado')),falla=h('p',{className:'peligro',role:'alert',hidden:true});
  const pinta=async()=>{const e=await invoke('voz_estado').catch(()=>({lista:false,bajado:0}));
    s.replaceChildren(h('legend',{},'Dictado'),h('p',{className:'tenue'},'Toca el micrófono junto al mensaje, o usa Ctrl+M. Tu voz se transcribe en este computador y no se guarda.'),
      h('div',{className:'campo idioma'},h('label',{htmlFor:'v-idioma'},'Idioma en que hablas'),h('select',{id:'v-idioma',onchange:x=>pref('idioma',x.target.value)},...IDIOMAS.map(([v,t])=>h('option',{value:v,selected:v===(pref('idioma')||'es')},t)))),
      h('div',{className:'acciones'},e.lista?h('button',{type:'button',className:'borde',onclick:()=>invoke('voz_quitar').then(pinta,x=>{falla.textContent=String(x);falla.hidden=false})},'Quitar el dictado'):h('button',{type:'button',className:'borde',onclick:()=>instalarVoz(pinta)},'Descargar el dictado'),h('span',{className:'tenue'},e.lista?'Ocupa unos 195 MB':'Pesa unos 195 MB')),falla)};
  pinta();return s}

$('dictar').append(icono('microfono'));$('dictar').onclick=empezarDictado;
document.addEventListener('keydown',e=>{if(e.target.closest?.('#p-terminal'))return;const m=e.ctrlKey&&!e.altKey&&!e.shiftKey&&e.key.toLowerCase()==='m';
  if(dictado){if(e.key==='Escape')cancelarDictado();else if(m||e.key==='Enter'&&!e.target.closest?.('#dictado'))terminarDictado();else return;e.preventDefault();e.stopPropagation()}
  else if(m&&$('pantalla').hidden&&!document.querySelector('dialog[open]')){e.preventDefault();empezarDictado()}},true);
