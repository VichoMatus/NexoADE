/* Editor de texto: el texto se escribe en un textarea transparente y los colores van debajo, línea por línea. */
const listaDe=t=>new Set(t.split(' '));
const C_LIKE='if else for while do switch case default break continue return new try catch finally throw class interface enum extends implements import package public private protected static final abstract void this super const struct';
const CLAVES={js:C_LIKE+' var let function async await yield of in typeof instanceof delete export from as get set type declare namespace readonly keyof satisfies debugger with',
  rs:'as async await break const continue crate dyn else enum extern fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait type unsafe use where while',
  py:'and as assert async await break class continue def del elif else except finally for from global if import in is lambda match case nonlocal not or pass raise return try while with yield self',
  sh:'if then else elif fi for while until do done case esac in function select return exit local export set unset shift source alias echo cd end begin and or not',
  go:'break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var',
  c:C_LIKE+' auto extern inline sizeof typedef union unsigned signed volatile goto using namespace template typename virtual override operator delete friend constexpr int char float double long short bool string var async await out ref get set foreach in is as',
  rb:'def end class module if elsif else unless case when while until for in do begin rescue ensure return yield self super require require_relative include attr_accessor and or not then next break',
  php:C_LIKE+' function echo print foreach as use namespace fn match trait require require_once include elseif endif endforeach global isset unset',
  kt:C_LIKE+' fun val var when object companion data sealed override open internal lateinit in is as by init constructor let func guard where extension protocol self mut late required async await yield on with mixin get set def trait',
  lua:'and break do else elseif end for function goto if in local not or repeat return then until while',
  r:'if else for while repeat function return next break in library require',
  sql:'select from where insert into values update set delete create alter drop table view index primary key foreign references join left right inner outer full cross on group by order having limit offset union all distinct as and or not null is in like between exists case when then else end begin commit rollback default unique constraint with returning if'};
const FIJOS=listaDe('true false null undefined None True False nil NaN Infinity NULL TRUE FALSE Some Ok Err');
const NUM='\\b(?:0[xXbBoO][\\da-fA-F_]+|\\d[\\d_]*(?:\\.\\d[\\d_]*)?(?:[eE][+-]?\\d+)?)\\w*',DOBLE='"(?:\\\\.|[^"\\\\])*"?',SIMPLE="'(?:\\\\.|[^'\\\\])*'?",PALABRA='[\\p{L}_$][\\p{L}\\p{N}_$]*',NUMERAL='(?<=^|\\s)#.*',BARRAS='//.*',NOTA=['com','/\\*','*/'];
const REGEX_JS='(?<=(?:^|[=(,:;!&|?{}\\[]|return)\\s*)/(?![*/ ])(?:\\\\.|\\[(?:\\\\.|[^\\]\\\\])*\\]|[^/\\\\\\[])+/[a-z]*';
// Cada regla es [clase, expresión] o, si puede seguir en otra línea, [clase, inicio, fin]. Gana la primera.
const codigo=(nombre,claves,...reglas)=>({nombre,claves:listaDe(CLAVES[claves]),mayus:claves==='sql',reglas:[...reglas,['num',NUM],['',PALABRA]]});
const PLANTILLA=['cad','`','`'],TRIPLES=[['cad','"""','"""'],['cad',"'''","'''"]],BOOLEANO=['num','\\b(?:true|false|null|yes|no|on|off)\\b'];
const LENGUAS={js:codigo('JavaScript','js',['com',BARRAS],NOTA,PLANTILLA,['cad',DOBLE],['cad',SIMPLE],['cad',REGEX_JS]),rs:codigo('Rust','rs',['com',BARRAS],NOTA,['cad','r#"','"#'],['cad','"(?=(?:\\\\.|[^"\\\\])*$)','"'],['cad',DOBLE],['cad',"'(?:\\\\[^']+|[^'\\\\])'"],['fun','\\b\\w+!'],['atr',"'\\w+"],['atr','#!?\\[[^\\]]*\\]']),
  py:codigo('Python','py',['com','#.*'],...TRIPLES,['cad',DOBLE],['cad',SIMPLE],['atr','@[\\w.]+']),sh:codigo('Shell','sh',['com',NUMERAL],['cad',DOBLE],['cad',"'[^']*'?"],['tip','\\$(?:\\w+|\\{[^}]*\\}|[@#?*!$-])'],['atr','(?<=\\s)--?[\\w-]+']),go:codigo('Go','go',['com',BARRAS],NOTA,PLANTILLA,['cad',DOBLE],['cad',SIMPLE]),
  c:codigo('C','c',['com',BARRAS],NOTA,['atr','^\\s*#\\s*\\w+'],['cad',DOBLE],['cad',SIMPLE]),kt:codigo('Código','kt',['com',BARRAS],NOTA,TRIPLES[0],['cad',DOBLE],['cad',SIMPLE],['atr','@\\w+']),php:codigo('PHP','php',['com',BARRAS],['com',NUMERAL],NOTA,['cad',DOBLE],['cad',SIMPLE],['tip','\\$\\w+']),
  rb:codigo('Ruby','rb',['com',NUMERAL],['cad',DOBLE],['cad',SIMPLE],['atr',':\\w+|@\\w+']),lua:codigo('Lua','lua',['com','--\\[\\[','\\]\\]'],['com','--.*'],['cad',DOBLE],['cad',SIMPLE]),r:codigo('R','r',['com','#.*'],['cad',DOBLE],['cad',SIMPLE]),sql:codigo('SQL','sql',['com','--.*'],NOTA,['cad',"'(?:''|[^'])*'?"],['tip',DOBLE]),
  json:{nombre:'JSON',reglas:[['com',BARRAS],NOTA,['atr','"(?:\\\\.|[^"\\\\])*"(?=\\s*:)'],['cad',DOBLE],['num','-?'+NUM],BOOLEANO]},
  yaml:{nombre:'YAML',reglas:[['com',NUMERAL],['atr','(?<=^\\s*(?:- +)*)[\\w.$/@"\'-][^:#]*(?=:(?:\\s|$))'],['cad',DOBLE],['cad',SIMPLE],['tip','[&*]\\w+|^---.*'],['num','(?<=[\\s\\[,])-?'+NUM+'(?=\\s*(?:$|[,\\]#]))'],BOOLEANO]},
  toml:{nombre:'Configuración',reglas:[['com','(?<=^|\\s)[#;].*'],...TRIPLES,['tip','^\\s*\\[.*\\]'],['atr','^\\s*[\\w."\'-]+(?=\\s*=)'],['cad',DOBLE],['cad',SIMPLE],['num',NUM],BOOLEANO]},
  css:{nombre:'CSS',reglas:[NOTA,['com','(?<!:)//.*'],['cad',DOBLE],['cad',SIMPLE],['cla','@[\\w-]+|!important'],['num','#(?:[\\da-fA-F]{8}|[\\da-fA-F]{6}|[\\da-fA-F]{3,4})\\b(?=[^{]*(?:;|$|\\}))'],['atr','--[\\w-]+|[\\w-]+(?=\\s*:(?!:)[^{]*(?:;|\\}|$))'],['tip','[.#][\\p{L}_-][\\w-]*|::?[a-z-]+(?=[^;}]*[{,])'],['num','-?(?:\\d*\\.)?\\d+(?:%|[a-z]+)?'],['fun','[\\w-]+(?=\\()']]},
  html:{nombre:'HTML',html:true,reglas:[['com','<!--','-->'],['cla','<[/!?]?[\\w:-]+|/?>'],['atr','(?<=\\s)[\\w:@.#-]+(?==)'],['cad','(?<==)(?:"[^"]*"?|\'[^\']*\'?)'],['num','&#?\\w+;']]},
  md:{nombre:'Markdown',reglas:[['cad','^\\s*```.*','^\\s*```'],['cla','^#{1,6} .*'],['com','^\\s*>.*'],['cad','`[^`]+`'],['tip','\\*\\*[^*]+\\*\\*'],['fun','!?\\[[^\\]]*\\]\\([^)]*\\)'],['num','^\\s*(?:[-*+]|\\d+[.)])(?= )|^-{3,}$']]},texto:{nombre:'Texto',reglas:[]}};
const LENGUA_DE=Object.fromEntries(Object.entries({js:'js mjs cjs jsx ts mts cts tsx',rs:'rs',py:'py pyw',sh:'sh bash zsh fish',go:'go',c:'c h cpp cc cxx hpp hh cs',kt:'java kt kts swift dart scala gradle',php:'php',rb:'rb',lua:'lua',r:'r',sql:'sql',json:'json jsonc json5 jsonl ipynb',yaml:'yaml yml',toml:'toml ini conf cfg properties env lock service desktop',css:'css scss sass less',html:'html htm xml svg vue svelte astro xhtml',md:'md mdx markdown'}).flatMap(([k,v])=>v.split(' ').map(x=>[x,k])));
const NOMBRES={ts:'TypeScript',tsx:'TypeScript',mts:'TypeScript',cts:'TypeScript',cpp:'C++',cc:'C++',hpp:'C++',cs:'C#',java:'Java',kt:'Kotlin',swift:'Swift',dart:'Dart',scala:'Scala',svg:'SVG',xml:'XML',vue:'Vue',svelte:'Svelte',scss:'SCSS',toml:'TOML'};
function lenguaDe(ruta){const n=ruta.split('/').pop().toLowerCase(),e=/^\.env/.test(n)?'env':/^(dockerfile|makefile|justfile|\.gitignore|\.dockerignore)/.test(n)?'sh':n==='cargo.lock'||n.includes('.')?n.split('.').pop():'',L=LENGUAS[Object.hasOwn(LENGUA_DE,e)?LENGUA_DE[e]:'texto'];
  if(!L.re){L.re=new RegExp(L.reglas.map(r=>`(${r[1]})`).join('|')||'(?!)','gu');L.fin=L.reglas.map(r=>r[2]&&new RegExp(r[2].startsWith('^')||r[2].startsWith('\\')?r[2]:r[2].replace(/[.*+?^${}()|[\]\\]/g,'\\$&'),'gu'))}return{...L,nombre:NOMBRES[e]||L.nombre}}
// Devuelve los trozos de una línea y el número de la regla que sigue abierta al terminar, o null.
function colorear(t,abierta,L){const v=[],pon=(c,x)=>x&&v.push([c,x]);let i=0;if(t.length>4000)return[[['',t]],abierta];
  const seguir=(j,desde)=>{const f=L.fin[j];f.lastIndex=desde;let m;while((m=f.exec(t))&&L.reglas[j][0]==='cad'&&L.reglas[j][2].length===1&&/(?:^|[^\\])(?:\\\\)*\\$/.test(t.slice(0,m.index)));return m?m.index+m[0].length:-1};
  if(abierta!=null){const f=seguir(abierta,0);if(f<0)return[[[L.reglas[abierta][0],t]],abierta];pon(L.reglas[abierta][0],t.slice(0,f));i=f}
  for(;;){L.re.lastIndex=i;const m=L.re.exec(t);if(!m){pon('',t.slice(i));return[v,null]}pon('',t.slice(i,m.index));const j=m.slice(1).findIndex(x=>x!==undefined);let c=L.reglas[j][0];i=m.index+m[0].length;if(!m[0])return[[...v,['',t.slice(i)]],null];
    if(L.reglas[j][2]){const f=seguir(j,i);if(f<0){pon(c,t.slice(m.index));return[v,j]}i=f;pon(c,t.slice(m.index,f));continue}
    if(L.claves&&c===''){const p=m[0],antes=t[m.index-1];c=antes==='.'?(/^\s*\(/.test(t.slice(i,i+9))?'fun':''):L.claves.has(L.mayus?p.toLowerCase():p)?'cla':FIJOS.has(p)?'num':/^\s*!?\(/.test(t.slice(i,i+9))?'fun':/^\p{Lu}/u.test(p)?'tip':''}
    pon(c,m[0])}}

const MAX_LINEAS=6000;
/** `al.cambio(sucio)` avisa cuando empieza o deja de haber algo sin guardar. */
function crearEditor(ruta,texto,al){const L=lenguaDe(ruta),papel=h('div',{className:'renglones','aria-hidden':'true'}),area=h('textarea',{'aria-label':'Contenido de '+ruta,spellcheck:false,wrap:'off',autocomplete:'off',autocapitalize:'off'}),marco=h('div',{className:'marco'},h('div',{className:'fondo-editor'},papel,area)),lugar=h('span'),sangria=h('span'),motivo=h('span',{className:'motivo'}),aviso=h('div',{className:'choque',role:'alert',hidden:true}),
  el=h('div',{className:'editor'},aviso,marco,h('footer',{},lugar,motivo,h('span',{className:'hueco'}),sangria,h('span',{},L.nombre)));
  let lineas=[],nodos=[],inicio=[],fin=[],original=texto,sucio=false,activa=null,nuevas=new Set,unidad='  ',soltar=false,ancho='';
  const pintar=(i,st)=>{const[v,f]=colorear(lineas[i],st,L);nodos[i].replaceChildren(...v.map(([c,x])=>c?h('i',{className:c},x):x));inicio[i]=st;fin[i]=f;return f};
  // Solo se vuelve a dibujar lo que cambió y, si quedó algo abierto, lo que sigue.
  function dibujar(t){const ls=t.split('\n'),n=lineas.length,m=ls.length;let a=0,z=0;while(a<n&&a<m&&ls[a]===lineas[a])a++;while(z<n-a&&z<m-a&&ls[m-1-z]===lineas[n-1-z])z++;
    // Agregar o quitar líneas obliga a numerarlas todas, así que se reutilizan las que hay.
    const usa=Math.min(n,m)-a-z,frescas=[...nodos.slice(a,a+usa),...Array.from({length:m-z-a-usa},()=>h('div'))];for(const x of nodos.slice(a+usa,n-z))x.remove();if(m>n)z?nodos[n-z].before(...frescas.slice(usa)):papel.append(...frescas.slice(usa));
    nodos=[...nodos.slice(0,a),...frescas,...nodos.slice(n-z)];inicio=[...inicio.slice(0,a),...frescas.map(()=>null),...inicio.slice(n-z)];fin=[...fin.slice(0,a),...frescas.map(()=>null),...fin.slice(n-z)];lineas=ls;
    let st=a?fin[a-1]:null;for(let i=a;i<m;i++){if(i>=m-z&&inicio[i]===st)break;st=pintar(i,st)}
    const an=String(m).length+'ch';if(an!==ancho)marco.style.setProperty('--ancho',ancho=an)}
  const marcar=()=>nodos.forEach((x,i)=>x.classList.toggle('mas',!sucio&&nuevas.has(i+1)));
  function ubicar(){const p=area.selectionStart,antes=area.value.slice(0,p),l=antes.split('\n').length,c=p-antes.lastIndexOf('\n');if(activa!==nodos[l-1]){activa?.classList.remove('aqui');activa=nodos[l-1];activa?.classList.add('aqui')}
    const sel=Math.abs(area.selectionEnd-p);lugar.textContent=`Línea ${l}, columna ${c}${sel?` (${sel} ${sel===1?'seleccionado':'seleccionados'})`:''}`}
  function revisar(){const s=area.value!==original;if(s!==sucio){sucio=s;marcar();al.cambio(s)}else if(s)al.cambio(true)}
  const poner=s=>{if(!document.execCommand('insertText',false,s)){area.setRangeText(s,area.selectionStart,area.selectionEnd,'end');area.dispatchEvent(new Event('input'))}};
  area.oninput=()=>{dibujar(area.value);revisar();ubicar()};
  for(const e of['keyup','pointerup','focus','select'])area.addEventListener(e,ubicar);
  // El cuadro mide lo mismo que el texto: quien se desplaza es el marco.
  area.onscroll=()=>{area.scrollTop=area.scrollLeft=0};
  area.onkeydown=e=>{if(area.readOnly||e.isComposing)return;const v=area.value,a=area.selectionStart,b=area.selectionEnd,desde=v.lastIndexOf('\n',a-1)+1;
    if(e.key==='Escape'){soltar=true;return}if(e.key!=='Tab'){soltar=false}
    if(e.key==='Tab'&&!e.ctrlKey&&!e.altKey&&!soltar){e.preventDefault();
      if(!e.shiftKey&&!v.slice(a,b).includes('\n'))return poner(unidad==='\t'?'\t':' '.repeat(unidad.length-(a-desde)%unidad.length));
      let hasta=v.indexOf('\n',b>a&&v[b-1]==='\n'?b-1:b);if(hasta<0)hasta=v.length;const viejo=v.slice(desde,hasta),nuevo=viejo.split('\n').map(l=>e.shiftKey?l.replace(unidad==='\t'?/^(\t| {1,4})/:new RegExp(`^(\\t| {1,${unidad.length}})`),''):l?unidad+l:l).join('\n');if(nuevo===viejo)return;
      area.setSelectionRange(desde,hasta);poner(nuevo);if(a===b){const p=Math.max(desde,a+nuevo.length-viejo.length);area.setSelectionRange(p,p)}else area.setSelectionRange(desde,desde+nuevo.length);ubicar()}
    else if(e.key==='Enter'&&!e.ctrlKey&&!e.shiftKey&&!e.altKey){e.preventDefault();const linea=v.slice(desde,a),s=linea.match(/^[ \t]*/)[0],abre=/[{(\[]\s*$/.test(linea)||L.nombre==='Python'&&/:\s*$/.test(linea);poner('\n'+s+(abre?unidad:''))}};
  function cargar(t,guardado=t){original=guardado;area.value=t;const s=t.match(/^(\t| {2,8})(?=\S)/m)?.[1];unidad=s==='\t'?'\t':s?' '.repeat(s.length>4?4:s.length===3?2:s.length):'  ';sangria.textContent=unidad==='\t'?'Tabulaciones':unidad.length+' espacios';dibujar(t);sucio=t!==original;marcar();ubicar()}
  cargar(texto);
  return{el,area,marco,get texto(){return area.value},get sucio(){return sucio},cargar(t,g){const p=area.selectionStart,arriba=marco.scrollTop;cargar(t,g);area.setSelectionRange(p,p);marco.scrollTop=arriba;ubicar()},
    guardado(t){original=t;revisar();marcar()},fijar(m){area.readOnly=!!m;motivo.textContent=m||'';el.classList.toggle('fijo',!!m)},lineasNuevas(s){nuevas=s||new Set;marcar()},
    avisar(t,...botones){aviso.hidden=!t;aviso.replaceChildren(h('span',{},t||''),...botones.map(([n,f],i)=>h('button',{type:'button',className:i?'borde':'blanco',onclick:f},n)))}}}
