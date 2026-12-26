// Conectar un celular: el código QR, quién tiene acceso y la confirmación de cada uno.

// QR de tamaño fijo (versión 4, corrección baja): alcanza para 78 letras y la dirección usa cerca de 60.
function qr(texto){const N=33,b=[...new TextEncoder().encode(texto)];if(b.length>78)throw Error('La dirección es muy larga para el código QR.');
  const bits=[0,1,0,0];const pon=(v,n)=>{for(let i=n-1;i>=0;i--)bits.push(v>>i&1)};pon(b.length,8);b.forEach(x=>pon(x,8));bits.push(0,0,0,0);
  const d=[];for(let i=0;i<bits.length;i+=8)d.push(parseInt(bits.slice(i,i+8).join('').padEnd(8,'0'),2));for(let r=0xec;d.length<80;r^=0xec^0x11)d.push(r);
  // Reed-Solomon: 20 bytes de corrección.
  const por=(x,y)=>{let z=0;for(let i=7;i>=0;i--){z=z<<1^(z>>7)*0x11d;z^=(y>>i&1)*x}return z};let g=Array(19).fill(0).concat(1),raiz=1;
  for(let i=0;i<20;i++){g=g.map((c,j)=>por(c,raiz)^(g[j+1]??0));raiz=por(raiz,2)}
  let r=Array(20).fill(0);for(const x of d){const f=x^r.shift();r.push(0);r=r.map((c,j)=>c^por(g[j],f))}
  const todo=[...d,...r],m=Array.from({length:N},()=>Array(N).fill(0)),fijo=m.map(f=>f.map(()=>false)),fija=(x,y,v)=>{if(x>=0&&y>=0&&x<N&&y<N){m[y][x]=+v;fijo[y][x]=true}};
  for(let i=0;i<N;i++){fija(6,i,i%2===0);fija(i,6,i%2===0)}
  for(const[cx,cy]of[[3,3],[N-4,3],[3,N-4]])for(let y=-4;y<5;y++)for(let x=-4;x<5;x++){const l=Math.max(Math.abs(x),Math.abs(y));fija(cx+x,cy+y,l!==2&&l!==4)}
  for(let y=-2;y<3;y++)for(let x=-2;x<3;x++)fija(26+x,26+y,Math.max(Math.abs(x),Math.abs(y))!==1);
  // Formato: corrección baja y máscara 0.
  const f=0b111011111000100,q=i=>f>>i&1;for(let i=0;i<6;i++)fija(8,i,q(i));fija(8,7,q(6));fija(8,8,q(7));fija(7,8,q(8));for(let i=9;i<15;i++)fija(14-i,8,q(i));
  for(let i=0;i<8;i++)fija(N-1-i,8,q(i));for(let i=8;i<15;i++)fija(8,N-15+i,q(i));fija(8,N-8,1);
  let i=0;for(let c=N-1;c>0;c-=2){if(c===6)c=5;for(let v=0;v<N;v++)for(let j=0;j<2;j++){const x=c-j,y=(c+1&2)===0?N-1-v:v;if(fijo[y][x])continue;m[y][x]=(i<800?todo[i>>3]>>7-(i&7)&1:0)^((x+y)%2===0?1:0);i++}}
  return m}
function dibujoQr(texto){const m=qr(texto);let p='';m.forEach((f,y)=>f.forEach((v,x)=>{if(v)p+=`M${x+4} ${y+4}h1v1h-1z`}));return s('svg',{class:'qr',viewBox:'0 0 41 41',role:'img','aria-label':'Código QR para abrir NexoADE en el celular'},s('rect',{width:41,height:41,fill:'#fff'}),s('path',{d:p,fill:'#000'}))}

const CEL={v:null,url:null,desde:0};
const leerCel=async()=>{CEL.v=await invoke('celular_estado');const d=$('celular'),on=!!CEL.v.direccion;if(!on)CEL.url=null;$('ver-celular').classList.toggle('activo',on);if(CEL.v.pedido&&!d.open){d.showModal()}if(d.open)await pintarCel()};
async function pintarCel(){const d=$('celular'),v=CEL.v,on=!!v.direccion,haz=(f,...a)=>intentarCel(async()=>{await invoke(f,...a);await leerCel()}),cerrar=h('button',{type:'button',className:'icono cerrar-cel',title:'Cerrar','aria-label':'Cerrar',onclick:()=>d.close()},icono('x'));
  if(v.pedido){const no=h('button',{type:'button',className:'borde',onclick:haz('celular_responder',{si:false})},'No permitir');
    d.replaceChildren(h('h2',{id:'celular-titulo'},'¿Dejar entrar a este celular?'),h('p',{className:'numero-cel'},v.pedido.numero),h('p',{},`${v.pedido.nombre} quiere conectarse. Permítelo solo si ves este mismo número en tu celular. Podrá escribirles a los agentes y leer los chats de tus proyectos.`),h('div',{className:'acciones'},no,h('button',{type:'button',className:'blanco',onclick:haz('celular_responder',{si:true})},'Permitir')));no.focus();return}
  if(on&&(!CEL.url||Date.now()-CEL.desde>150000)){CEL.url=await invoke('celular_codigo');CEL.desde=Date.now()}
  const lista=v.celulares.length?h('div',{className:'lista-cel'},h('h3',{},'Celulares con acceso'),h('ul',{},...v.celulares.map(c=>h('li',{},icono('celular'),h('span',{},c.nombre),h('small',{className:'tenue'},hace(c.visto)==='ahora'?'Conectado hace poco':'Visto hace '+hace(c.visto)),h('button',{type:'button',onclick:haz('celular_quitar',{id:c.id})},'Quitar acceso'))))):null;
  const ayuda=v.abrir?h('div',{className:'ayuda-cel'},h('p',{},h('strong',{},'Tu computador tiene un cortafuegos activo.'),' Si la página no carga en el celular, ejecuta esto una vez en una terminal. Solo abre el paso a tu red local.'),bloque(v.abrir)):null;
  d.replaceChildren(cerrar,h('h2',{id:'celular-titulo'},'NexoADE en tu celular'),
    ...(on?[h('p',{className:'tenue'},'Escanea el código con la cámara. El celular debe estar en la misma red wifi.'),dibujoQr(CEL.url),h('p',{className:'tenue centro'},'El código sirve una vez y se renueva solo.'),ayuda,lista,h('div',{className:'acciones'},h('button',{type:'button',className:'borde',onclick:haz('celular_apagar')},'Desactivar'))]
    :[v.otra_red?h('p',{role:'status'},'Se desactivó porque este computador cambió de red.'):null,h('p',{},'Mira cómo va tu equipo y escríbele desde el celular, conectado a la misma red wifi. El computador debe seguir encendido y con NexoADE abierto.'),h('p',{className:'tenue'},'La conexión no va cifrada: actívala solo en una red de confianza, como la de tu casa. Se desactiva al cerrar NexoADE.'),lista,h('div',{className:'acciones'},h('button',{type:'button',className:'blanco',onclick:haz('celular_encender')},'Activar'))]).filter(Boolean))}
const intentarCel=f=>async()=>{const d=$('celular');try{await f()}catch(e){d.querySelector('.falla-cel')?.remove();d.append(h('p',{className:'peligro falla-cel',role:'alert'},String(e?.message||e)))}};
$('ver-celular').append(icono('celular'));$('ver-celular').onclick=intentarCel(async()=>{$('celular').showModal();await leerCel()});
listen('celular',()=>leerCel().catch(console.error));
setInterval(()=>{if($('celular').open&&CEL.v?.direccion&&!CEL.v.pedido)leerCel().catch(console.error)},15000);
