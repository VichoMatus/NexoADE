// Tamaño de la app y movimiento de la rueda del mouse.

const ESCALAS=[.7,.8,.9,1,1.1,1.25,1.4,1.6,1.8];
let escala=1,relojEscala;
const alEscalar=new Set;
async function escalar(v,callado){escala=ESCALAS.reduce((a,b)=>Math.abs(b-v)<Math.abs(a-v)?b:a);await invoke('escalar',{valor:escala});localStorage.setItem('escala',escala);alEscalar.forEach(f=>f());
  if(callado)return;const e=$('escala');e.textContent=Math.round(escala*100)+' %';e.hidden=false;clearTimeout(relojEscala);relojEscala=setTimeout(()=>e.hidden=true,1100)}
const pasoEscala=d=>escalar(ESCALAS[Math.max(0,Math.min(ESCALAS.length-1,ESCALAS.indexOf(escala)+d))]);
if(localStorage.getItem('escala'))escalar(+localStorage.getItem('escala')||1,true).catch(console.error);
document.addEventListener('keydown',e=>{if(!e.ctrlKey||e.altKey)return;const d={'+':1,'=':1,'-':-1,'_':-1,'0':0}[e.key];if(d===undefined)return;e.preventDefault();(d?pasoEscala(d):escalar(1)).catch(console.error)});
function apariencia(){const v=h('output',{className:'cifra-escala'}),menos=h('button',{type:'button',className:'borde','aria-label':'Achicar',onclick:()=>pasoEscala(-1)},'−'),mas=h('button',{type:'button',className:'borde','aria-label':'Agrandar',onclick:()=>pasoEscala(1)},'+'),normal=h('button',{type:'button',onclick:()=>escalar(1)},'Volver a 100 %');
  const ver=()=>{if(v.isConnected===false&&v.puesto)return alEscalar.delete(ver);v.textContent=Math.round(escala*100)+' %';menos.disabled=escala===ESCALAS[0];mas.disabled=escala===ESCALAS.at(-1);normal.hidden=escala===1};ver();setTimeout(()=>v.puesto=true);alEscalar.add(ver);
  return h('fieldset',{},h('legend',{},'Tamaño de la app'),h('p',{className:'tenue'},'Achícala para ver más texto a la vez o agrándala para leer mejor.'),h('div',{className:'control-escala'},menos,v,mas,normal),h('p',{className:'nota'},'También con Ctrl y +, Ctrl y −, o Ctrl y la rueda del mouse. Ctrl y 0 vuelve al tamaño normal.'))}

// El motor web reinicia su suavizado con cada aviso de la rueda: con una rueda libre, la página casi no avanza hasta que se detiene.
// Aquí el destino se acumula y la página lo sigue de cerca. El panel táctil, que no avisa en pasos parejos, conserva su inercia.
const giro={e:null,meta:0,y:0,t:0,visto:0,cuadro:0};
const puedeBajar=(e,d)=>d<0?e.scrollTop>0:e.scrollTop+e.clientHeight<e.scrollHeight-1;
function rodable(e,d){for(;e&&e!==document.documentElement;e=e.parentElement)if(e.scrollHeight>e.clientHeight+1&&/auto|scroll/.test(getComputedStyle(e).overflowY)&&puedeBajar(e,d))return e;return null}
function avanzar(t){const g=giro,e=g.e;g.cuadro=0;if(!e?.isConnected||Math.abs(e.scrollTop-g.y)>2){g.e=null;return}
  const falta=g.meta-g.y,dt=Math.min(50,t-g.t);g.t=t;g.y=Math.abs(falta)<1?g.meta:g.y+falta*(1-Math.exp(-dt/40));e.scrollTop=g.y;const real=e.scrollTop;if(Math.abs(real-g.y)>2){g.meta=g.y=real}if(g.y!==g.meta)g.cuadro=requestAnimationFrame(avanzar)}
let restoEscala=0;
addEventListener('wheel',ev=>{const pasos=ev.wheelDeltaY/-120;
  if(ev.ctrlKey){ev.preventDefault();restoEscala+=pasos;if(Math.abs(restoEscala)>=1){pasoEscala(restoEscala<0?1:-1).catch(console.error);restoEscala=0}return}
  if(ev.defaultPrevented||ev.shiftKey||ev.deltaX||!ev.deltaY||ev.wheelDeltaY%15)return;
  const g=giro,ahora=performance.now(),mismo=g.e?.isConnected&&ahora-g.visto<250&&g.e.contains(ev.target)?g.e:null,e=mismo||rodable(ev.target,ev.deltaY);if(!e)return;ev.preventDefault();g.visto=ahora;
  if(e!==g.e||!g.cuadro){g.e=e;g.meta=g.y=e.scrollTop;g.t=ahora}
  g.meta=Math.max(0,Math.min(e.scrollHeight-e.clientHeight,g.meta+ev.deltaY));if(!g.cuadro)g.cuadro=requestAnimationFrame(avanzar)},{passive:false});
