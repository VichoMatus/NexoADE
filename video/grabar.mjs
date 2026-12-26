// Graba el video de presentación:  node video/grabar.mjs [segundos sueltos para probar, ej. 5 12.5]
// Necesita playwright-core (o PLAYWRIGHT con su ruta), Chromium, ffmpeg y Python con Pillow y numpy. Deja presentacion.mp4 y presentacion.webp en esta carpeta.
import http from 'node:http';import{readFile,mkdir,mkdtemp,rm}from'node:fs/promises';import{tmpdir}from'node:os';import{spawn}from'node:child_process';import path from'node:path';
const aqui=import.meta.dirname,raiz=path.dirname(aqui),FPS=30;
const{chromium}=(await import(process.env.PLAYWRIGHT||'playwright-core')).default;
const TIPOS={'.html':'text/html','.js':'text/javascript','.css':'text/css','.svg':'image/svg+xml'};
const servidor=http.createServer(async(q,r)=>{try{const f=path.join(raiz,path.normalize(new URL(q.url,'http://x').pathname));const d=await readFile(f);r.writeHead(200,{'Content-Type':TIPOS[path.extname(f)]||'application/octet-stream'});r.end(d)}catch{r.writeHead(404).end()}});
await new Promise(l=>servidor.listen(0,'127.0.0.1',l));const base=`http://127.0.0.1:${servidor.address().port}`;
const nav=await chromium.launch({executablePath:process.env.CHROMIUM||'/usr/bin/chromium'}),pag=await nav.newPage({viewport:{width:1920,height:1080},locale:'es-CL'});
pag.on('pageerror',e=>console.error('Error en la página:',e.message));pag.on('console',m=>m.type()==='error'&&console.error(m.text()));
await pag.clock.install({time:new Date('2026-01-15T10:00:00')});
// La interfaz pide su puente al cargar; se le entrega uno que espera al guion.
await pag.addInitScript(()=>{if(!location.pathname.startsWith('/ui/'))return;localStorage.clear();
  localStorage.setItem('proyectos',JSON.stringify(['/home/ana/proyectos/tienda']));localStorage.setItem('proyecto',JSON.stringify('/home/ana/proyectos/tienda'));localStorage.setItem('version',JSON.stringify('0.15.0'));
  let listo;const p=new Promise(r=>listo=r);window.puente={listo};window.__TAURI__={event:{listen:async(...a)=>(await p).event.listen(...a)},core:{invoke:async(...a)=>(await p).core.invoke(...a)}}});
await pag.goto(base+'/video/escena.html');
await pag.evaluate(()=>new Promise(r=>{app.onload=r;app.src='/ui/index.html'}));
await pag.clock.pauseAt(new Date('2026-01-15T10:01:00'));
await pag.evaluate(async()=>{await preparar();await document.fonts.ready});await pag.clock.runFor(500);
await pag.evaluate(()=>{W.eval("Object.assign(dist,{modo:'ancha'});const n=MODELOS.ancha.Mosaico();n.t=[18,42,40];n.h[2].t=[46,54];dist.ancha={n,o:[]};todo();document.activeElement.blur()")});await pag.clock.runFor(500);
const total=await pag.evaluate(()=>DURA*30),sueltos=process.argv.slice(2).map(s=>Math.round(s*FPS));
if(sueltos.length)await mkdir(aqui+'/cuadros',{recursive:true});
const mp4=path.join(aqui,'presentacion.mp4'),tmp=await mkdtemp(path.join(tmpdir(),'nexoade-')),mudo=tmp+'/mudo.mp4';let ff;
if(!sueltos.length)ff=spawn('ffmpeg',['-y','-loglevel','error','-f','image2pipe','-c:v','png','-framerate',String(FPS),'-i','-','-c:v','libx264','-preset','slow','-crf','25','-pix_fmt','yuv420p','-movflags','+faststart',mudo],{stdio:['pipe','inherit','inherit']});
for(let i=0;i<total;i++){
  await pag.evaluate(t=>cuadro(t),i/FPS);await pag.clock.runFor(i%3?33:34);
  if(ff){const b=await pag.screenshot({type:'png'});if(!ff.stdin.write(b))await new Promise(r=>ff.stdin.once('drain',r));if(i%150===0)console.log(`${i}/${total}`)}
  else if(sueltos.includes(i))await pag.screenshot({path:`${aqui}/cuadros/${String(i).padStart(4,'0')}.png`});
}
if(ff){ff.stdin.end();await new Promise(r=>ff.on('close',r));
  // GitHub no reproduce un MP4 dentro del README: ahí va esta versión animada.
  const correr=(...a)=>new Promise((l,m)=>spawn(a[0],a.slice(1),{stdio:'inherit'}).on('error',m).on('close',c=>c?m(Error(`${a[0]} terminó con error ${c}`)):l()));
  await correr('python3',aqui+'/musica.py',tmp+'/musica.wav');
  await correr('ffmpeg','-y','-loglevel','error','-i',mudo,'-i',tmp+'/musica.wav','-c:v','copy','-c:a','aac','-b:a','160k','-shortest','-movflags','+faststart',mp4);
  await correr('ffmpeg','-loglevel','error','-i',mp4,'-vf','fps=12,scale=960:-1:flags=lanczos',tmp+'/%04d.png');
  await correr('python3',aqui+'/animar.py',tmp,path.join(aqui,'presentacion.webp'))}
await rm(tmp,{recursive:true});
await nav.close();servidor.close();
