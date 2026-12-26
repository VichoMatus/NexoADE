// En el celular no existe Tauri: las mismas órdenes viajan por la red local.
window.__TAURI__={event:{listen:async()=>{}},core:{async invoke(orden,datos={},signal){let r;
  try{r=await fetch('/api/'+orden,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(datos),signal})}catch(e){if(e.name==='AbortError')throw e;throw Object.assign(Error('No hay conexión con tu computador.'),{corte:true})}
  if(!r.ok)throw Object.assign(Error(await r.text()),{codigo:r.status});return r.headers.get('Content-Type').includes('json')?r.json():r.arrayBuffer()}}};
