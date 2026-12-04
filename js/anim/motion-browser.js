import { HumanoidPlayback, loadMotionLibrary } from './humanoid-playback.js';
import { bindPreviewFit } from './motion-preview-fit.js';

import { localMotions, motionAvailable, legacyMotionAvailable, nativeRecord, nativePose } from './local-motions.js';

export function openMotionBrowser(app) {
  const match=app.match, pause=app.paused, camera=app.camera;
  const eye=camera.position.clone(), aim=camera.quaternion.clone(), center=eye.clone();
  const panel=app.ui.overlay('motion-browser');
  panel.style.cssText='background:transparent;pointer-events:none;display:flex;align-items:flex-end;justify-content:center';
  const bar=document.createElement('div');
  bar.style.cssText='pointer-events:auto;background:#17171a;color:white;padding:12px;display:flex;gap:8px;align-items:center;flex-wrap:wrap;max-width:96vw';
  panel.append(bar);
  const search=document.createElement('input'), select=document.createElement('select'), status=document.createElement('span');
  search.type='search';search.placeholder='Find a motion';search.setAttribute('aria-label','Find a motion');
  select.setAttribute('aria-label','Humanoid motion');
  const button=(label,action) => { const b=document.createElement('button');b.textContent=label;b.onclick=action;bar.append(b);return b; };
  bar.append(search,select);
  let native,previewFit,selection=0;
  let player,entries=[],filtered=[],bank,current,t=0,playing=true,closed=false;
  const maskedProps=new Map();
  const unmask=()=>{for (const [node, visible] of maskedProps) node.visible=visible; maskedProps.clear();};
  const frame=()=>{
    previewFit?.(t);
    if(current?.previewProps===false && native){
      // Skin and source pose only: do not aim gear or apply the equipped finger pose.
      match.sprites[0].model.traverse(node=>{
        if (!/^(Held_|Hip_Saya$)/.test(node.name)) return;
        if (!maskedProps.has(node)) maskedProps.set(node,node.visible);
        node.visible=false;
      });
    } else match.sprites[0].syncEquipment?.(false);
    const bones=player.byName;
    center.setFromMatrixPosition(bones.get('Hips').matrixWorld);
    const head=bones.get('Head').matrixWorld.elements;
    center.x=(center.x+head[12])*.5;
    center.y=Math.max(.72,center.y*.8+head[13]*.2)-.12;
    camera.position.set(center.x,center.y+.37,center.z+Math.max(5.0,3.8/camera.aspect));
    camera.lookAt(center);
  };
  const move=(step) => {
    if (!filtered.length) return;
    choose(filtered[(Math.max(0,filtered.indexOf(current))+step+filtered.length)%filtered.length]);
  };
  button('Previous',()=>move(-1));button('Next',()=>move(1));
  const toggle=button('Pause clip',()=>{playing=!playing;toggle.textContent=playing?'Pause clip':'Play clip';});
  const close=() => {
    if (closed) return;
    closed=true;selection++;native?.dispose();player?.restore();unmask();match.sprites[0].syncEquipment?.(false);camera.position.copy(eye);camera.quaternion.copy(aim);panel.remove();pause.el.hidden=false;pause.el.style.display='';
    if (app.match===match) app.paused=pause;
  };
  button('Back',close);bar.append(status);
  const choose=entry=>{
    const version=++selection;
    native?.dispose(); native=null; previewFit=null; unmask();
    player.restore();
    current=entry;t=0;select.value=String(entry.id);
    if(entry.folder) {
      status.textContent='Loading '+entry.name;
      nativeRecord(entry,match.f[0].def.id).then(record=>{
        if(closed || version!==selection)return;
        native=nativePose(match.sprites[0],record,{travel:true,support:entry.support});
        previewFit=bindPreviewFit(match.sprites[0],entry,record);t=0;native.sample(0);frame();
        status.textContent=entry.group+' · '+entry.duration.toFixed(1)+' s';
      }).catch(()=>{if(version===selection)status.textContent='Local clip unavailable for this fighter';});
      return;
    }
    previewFit=bindPreviewFit(match.sprites[0],entry);player.select(entry,bank.data);frame();
    status.textContent=entry.group+' · '+entry.duration.toFixed(1)+' s';
  };
  const filter=()=>{
    const terms=search.value.trim().toLowerCase().split(/[\s_-]+/).filter(Boolean);
    filtered=entries.filter(entry=>{
      const text=[entry.name,entry.group,entry.id,...(entry.aliases??[])].join(' ').toLowerCase().replace(/[_-]+/g,' ');
      return terms.every(term=>text.includes(term));
    });
    select.replaceChildren(...filtered.map(entry=>{
      const name=entry.name.replaceAll('_',' ');
      return new Option((entry.pack?entry.pack+' / ':'')+name+' ('+entry.id+')',String(entry.id));
    }));
    if (filtered.length) choose(filtered[0]); else {selection++;current=null;native?.dispose();native=null;player?.restore();unmask();status.textContent='No matching motions';}
  };
  search.oninput=filter;select.onchange=()=>choose(filtered.find(e=>e.id===Number(select.value)));
  for (const control of [search,select]) {
    control.addEventListener('keydown',event=>{
      event.stopPropagation();
      if (event.key==='Escape') {event.preventDefault();close();}
    });
  }
  pause.el.style.display='none';status.textContent='Loading motions…';
  app.paused={el:panel,dispose(){closed=true;selection++;native?.dispose();player?.restore();unmask();panel.remove();pause.el.remove();},nav(m){
    if (m.back || m.start) {close();return;}
    if (m.left || m.up) move(-1);
    if (m.right || m.down) move(1);
    if (m.ok) toggle.click();
    if (current && playing && (!current.folder || native)) {t=(t+1/60)%current.duration;(native??player).sample(t);frame();}
  }};
  Promise.all([loadMotionLibrary(),localMotions()]).then(([result,local])=>{
    if (closed || app.match!==match || !panel.isConnected) return;
    bank=result;
    const legacy=new Map(bank.entries.map(entry=>[entry.id,entry]));
    const replaced=new Set(local.flatMap(entry=>entry.replaces??[]));
    const nativeEntries=local.filter(entry=>motionAvailable(entry,match.f[0].def.id)).map(entry=>({...entry,aliases:[
      ...(entry.aliases??[]),...(entry.replaces??[]).flatMap(id=>[String(id),legacy.get(id)?.name??''])
    ]}));
    entries=bank.entries.filter(entry=>!replaced.has(entry.id) && legacyMotionAvailable(entry,match.f[0].def.id)).concat(nativeEntries);
    player=new HumanoidPlayback(match.sprites[0]);filter();
  }).catch(()=>{if (!closed) status.textContent='Could not load the motion library. Reopen to retry.';});
}
