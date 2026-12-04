// Node 24+: node --test tools/playtest/tamotsu-scimitar.mjs (installed native pack).
// TAMOTSU_QA_OUT=directory: also produce textured both-facing strips and a per-frame trace
// (Pillow; set TAMOTSU_PYTHON to select its interpreter). TAMOTSU_MOUNT_ONLY=1 tests
// the actual mounted equipment with only the sword pose disabled in memory: expected RED.
import assert from 'node:assert/strict';
import {test} from 'node:test';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {join} from 'node:path';
import {freemem} from 'node:os';
import {spawnSync} from 'node:child_process';
const root=new URL('../../',import.meta.url), three=new URL('vendor/three.module.js',root).href;
const pins={}, hash=b=>createHash('sha256').update(b).digest('hex'), out=process.env.TAMOTSU_QA_OUT;
if(out)mkdirSync(out,{recursive:true});
registerHooks({resolve(s,c,n){return s==='three'?{url:three,shortCircuit:true}:n(s,c);},load(u,c,n){const r=n(u,c);if(u.startsWith(new URL('js/',root).href)&&r.source!=null)pins[u.slice(root.href.length)]=hash(r.source);if(process.env.TAMOTSU_MOUNT_ONLY==='1'&&u===new URL('js/anim/tamotsu-scimitar.js',root).href){const source='export function tamotsuScimitarPose(_visual,play){return play;}';pins.mountOnlyOverride=hash(source);return {...r,source};}return r;}});
// The evidence writer uses Pillow only for texture decoding and the final labeled sheet;
// all poses, camera transforms, culling and z-buffering come from this replay.
function pillow(code,input,args=[]){const win=process.platform==='win32',custom=process.env.TAMOTSU_PYTHON;const r=spawnSync(custom||(win?'py':'python3'),[...(!custom&&win?['-3.11']:[]),'-c',code,...args],{input,maxBuffer:40*1024*1024});if(r.status!==0)throw Error(r.error?.message||r.stderr.toString());return r.stdout;}
async function bitmap(blob){if(!out)return {width:1,height:1,close(){}};
 const b=pillow(`import io,sys\nfrom PIL import Image\nim=Image.open(io.BytesIO(sys.stdin.buffer.read())).convert('RGB').resize((512,512),Image.Resampling.LANCZOS)\nsys.stdout.buffer.write(im.tobytes())`,Buffer.from(await blob.arrayBuffer()));assert.equal(b.length,512*512*3);return {width:512,height:512,rgb:b,close(){}};}
const T=await import(three), blobFetch=globalThis.fetch;
Object.assign(globalThis,{self:globalThis,location:{href:root.href},ProgressEvent:class{},Request:class extends Request{constructor(u,o){super(typeof u==='string'?new URL(u,root):u,o);}},createImageBitmap:bitmap,document:{createElement:()=>({getContext:()=>new Proxy({},{get:(_,k)=>/Gradient$/.test(k)?()=>({addColorStop(){}}):()=>{}})})},async fetch(req){const u=new URL(req.url??req,root);if(u.protocol==='blob:')return blobFetch(req);assert.ok(u.href.startsWith(root.href),'network not permitted');assert.ok(freemem()>8.3*2**30,'RAM floor');try{const b=readFileSync(u);pins[u.href.slice(root.href.length)]=hash(b);return new Response(b);}catch(e){if(e.code!=='ENOENT')throw e;return new Response(null,{status:404});}}});
const {Match}=await import('../../js/game.js'),{BY_ID}=await import('../../js/roster.js');
const {loadFighters}=await import('../../js/live-fighter.js'),{FX}=await import('../../js/fx.js');
const defs=[BY_ID.tamotsu,BY_ID.yasurugi],visuals=await loadFighters(defs),noop=new Proxy({},{get:()=>()=>0});
const meshList=o=>{const a=[];o?.traverse(m=>{if(m.isMesh)a.push(m);});return a;};
function fixture(){const scene=new T.Scene(),input={cur:{1:{},2:{}},prev:{1:{},2:{}},pressed(p,k){return this.cur[p][k]&&!this.prev[p][k];},rumble(){}},slashes=[];
 const fx=new Proxy({scene,unitPlane:new T.PlaneGeometry(),projectileMesh:FX.prototype.projectileMesh,dressProjectile:FX.prototype.dressProjectile,slash(f){slashes.push([f.side,f.move.name,f.mf]);},dropWeapon(){const o=new T.Group();scene.add(o);return o;}},{get:(o,k)=>o[k]??noop[k]});
 const m=new Match({p1:defs[0],p2:defs[1],arena:'kakita_garden',training:true,cpu:{},timer:0},{scene,camera:new T.PerspectiveCamera(32,16/9,.1,100),input,visuals,fx,audio:noop,hud:noop});
 const [a,b]=m.f, model=m.sprites[0].model,get=n=>model.getObjectByName(n);
 return {m,a,b,model,get,scene,slashes,async tick(raw={},other={}){input.prev=input.cur;input.cur={1:raw,2:other};m.step();await new Promise(setImmediate);scene.updateMatrixWorld(true);}};}
test('armed Tamotsu mounts the authored scimitar on his native body',async()=>{const q=fixture();try{await q.tick();assert.ok(q.get('Body_Base')?.isSkinnedMesh);assert.ok(q.m.sprites[1].model.getObjectByName('Held_Katana'),'positive control Yasurugi');assert.equal(q.a.disarmed,false);assert.ok(meshList(q.get('Held_Scimitar')).length,'armed native Tamotsu has no Held_Scimitar mesh');}finally{q.m.dispose();}});

const v=(x=0,y=0,z=0)=>new T.Vector3(x,y,z), pos=o=>o.getWorldPosition(v());
const gearNames=['Held_Scimitar','Ranged_Yumi','Nocked_Arrow','Back_Quiver'];
const visible=o=>{if(!o)return false;for(;o;o=o.parent)if(!o.visible)return false;return true;};
const near=(a,b,t=1e-7)=>assert.ok(Math.abs(a-b)<t,`expected ${b}, got ${a}`);
const prefix='art/True3d/tamotsu/', paths=['tamotsu_base.glb',...['scimitar','yumi','arrow','quiver'].map(s=>'weapons/tamotsu_'+s+'.glb')];
const expected=['d836d185141f46220e2e863d2983ab313b2c5f15b4eec4571e47648a5c9d9463','2a1b8b81159071e2663fde2b32ba34e7df4873e1644d77aefb1abcd0566cd7a1','52d07a113fc427eb11c53073294c1cba74f8b93909d92cf3d84887b98e7b8619','94b6ab9b982aa4e0124b94d49d7bbbc47a2828f2a8bfba9f396a7f58d36e6949','df47adfa5ed16c21170f50c4d6bdc7220bbb198a7e19ee3006d4f9351217478b'];
function glb(id){const b=readFileSync(new URL(prefix+paths[id],root)),n=b.readUInt32LE(12);return {g:JSON.parse(b.toString('utf8',20,20+n)),bin:b.subarray(28+n)};}
// Match runtime POSITION streams to the exact asset, not a named dummy node.
function geometryKeys(id){const {g,bin}=glb(id);return g.meshes.flatMap(m=>m.primitives.map(p=>{const a=g.accessors[p.attributes.POSITION],bv=g.bufferViews[a.bufferView];assert.equal(a.componentType,5126);assert.ok(!bv.byteStride||bv.byteStride===12);const off=(a.byteOffset??0)+(bv.byteOffset??0);return hash(bin.subarray(off,off+12*a.count));})).sort();}
function meshKeys(o){return meshList(o).map(m=>{const a=m.geometry.attributes.position;return hash(Buffer.from(a.array.buffer,a.array.byteOffset,a.array.byteLength));}).sort();}
test('scimitar art is 50% larger about its original grip',()=>{const q=fixture();try{
 const root=q.get('Held_Scimitar'), art=root.children[0], originalGrip=v(.58011088,.59870151,.02270549);
 root.updateWorldMatrix(true,true);const at=pt=>root.worldToLocal(art.localToWorld(pt));
 near(at(originalGrip.clone()).length(),0);near(at(originalGrip.clone().add(v(1,0,0))).length(),.34*1.5);
 }finally{q.m.dispose();}});
const frames=[],runs={};
function capture(q,face,sequence,label){if(out&&['heavy','light','horsearcher'].includes(sequence))renderPanel(q,face,sequence,label);}
function observe(q){const {a,b,m,get}=q,gear=gearNames.map(get),wp=n=>pos(get(n)),h=wp('RightHand'),s=wp('RightArm'),palm=h.clone().lerp(wp('RightHandMiddle1'),.76);
 m.camera.updateMatrixWorld(true);
 const row={mf:a.mf,pf:m.pf,state:a.state,x:a.x,face:a.facing,hp:b.hp,active:a.isActive(),hitbox:a.isActive()?a.hitbox():null,visible:gear.map(visible),right:h.clone().sub(s).toArray(),palm:palm.toArray()};
 if(row.visible[2])row.nock=gear[2].getObjectByName('arrow_shaft').localToWorld(v(0,-.14,0)).toArray();
 const blade=meshList(gear[0])[0];if(blade){const g=blade.geometry.attributes.position;
 // Use the actual apex vertex, selected by proximity to the measured tip in source coordinates, not a bounding-box corner or joint axis.
 let id=tipIds.get(g);if(id==null){let best=Infinity;for(let i=0;i<g.count;i++){const d=v().fromBufferAttribute(g,i).distanceToSquared(v(-.876,-.989,-.014));if(d<best){id=i;best=d;}}tipIds.set(g,id);}
 const tip=blade.localToWorld(v().fromBufferAttribute(g,id)),base=pos(gear[0]);row.tip=tip.toArray();row.grip=base.toArray();row.gripGap=palm.distanceTo(base);
 const d=tip.clone().project(m.camera).sub(base.clone().project(m.camera));row.screenRay=[d.x*m.camera.aspect*a.facing,d.y];row.heading=tip.clone().sub(base).normalize().toArray();}
 const p=m.projectiles.find(p=>p.owner===a&&p.kind==='arrow');if(p){const shaft=p.mesh.getObjectByName('arrow_shaft');row.flight={x:p.x,y:p.y,z:p.z,vx:p.vx,world:p.mesh.position.toArray(),dmg:p.dmg,life:p.life,nock:shaft?.localToWorld(v(0,-.14,0)).toArray(),visualArrow:!!shaft&&visible(shaft),authored:!!shaft&&shaft.geometry===gear[2]?.getObjectByName('arrow_shaft')?.geometry,forward:shaft?shaft.localToWorld(v(0,.68,0)).sub(shaft.localToWorld(v(0,-.14,0))).normalize().x*a.facing:null};}
 return row;}
const tipIds=new WeakMap(),specs={light:['A',5,3,10,38.25,.85*1.25],medium:['B',9,4,16,68,1.25],heavy:['C',16,5,30,144.5,1.08*1.25],kick:['D',6,3,12,38.25,.95],heavyKick:['HK',13,4,23,73.1,1.18],crKick:['D',6,4,14,38.25,1.05],sweep:['HK',16,4,28,61.2,1.24]};
async function reset(q,face,gap){q.m.startRound();q.m.slow=q.m.freeze=q.m.hitstop=0;q.a.x=-face*gap/2;q.b.x=face*gap/2;q.a.facing=face;q.b.facing=-face;
 for(let i=0;i<130;i++)await q.tick();assert.equal(q.a.facing,face);assert.equal(q.a.state,'idle');}
async function replay(face){const q=fixture(),{a,b,m,tick}=q,d={actions:{},boundary:[]};runs[face]=d;
 try{const fw=face>0?'right':'left',back=face>0?'left':'right';
 for(const name of [...Object.keys(specs),'horsearcher','bartercoin']){await reset(q,face,6.8);const rows=[],idle=observe(q);capture(q,face,name,'Guard');q.slashes.length=0;
 if(specs[name]){const btn=specs[name][0],down=['sweep','crKick'].includes(name);await tick({down,...(btn==='HK'?{hkPressed:true}:{[btn]:true})});}
 else{const dir=name==='horsearcher'?fw:back;await tick({down:true});await tick({down:true,[dir]:true});await tick({[dir]:true,A:true});}
 assert.equal(a.move?.name,name);const {startup,active,recovery,reach,dmg}=a.move;let minHP=b.hp,hitFrame=null;const afterMove=[];
 for(let n=0;n<120&&a.move;n++){const row=observe(q);if(rows.at(-1)?.mf!==row.mf){rows.push(row);const marks=new Map(name==='horsearcher'?[[5,'Draw'],[13,'Nock'],[14,'Release'],[18,'Flight'],[27,'Recovery']]:[[Math.floor(startup/2),'Load'],[startup,'Windup'],[startup+1,'Active'],[startup+active,'Finish'],[startup+active+Math.floor(recovery*.55),'Recover']]);if(marks.has(row.mf))capture(q,face,name,marks.get(row.mf)+' '+row.mf);}
 await tick();if(b.hp<minHP){minHP=b.hp;hitFrame??=a.mf;}}
 assert.equal(a.state,'idle');const returned=observe(q);for(let i=0;i<16;i++){if(name==='horsearcher')afterMove.push(observe(q));await tick();if(b.hp<minHP){minHP=b.hp;hitFrame??=startup+active+recovery+i+1;}}capture(q,face,name,'Guard return');
 d.actions[name]={idle,rows,returned,settled:observe(q),afterMove,minHP,hitFrame,slash:q.slashes.slice(),stats:[startup,active,recovery,dmg,...reach]};
 }
 // Crouch and air use separate native normal routes; jump normals return to jump before landing.
 d.variants={};for(const [name,button,air] of [['crLight','A',false],['crMedium','B',false],['crHeavy','C',false],['jLight','A',true],['jHeavy','C',true],['jKick','D',true]]){await reset(q,face,6.8);await tick(air?{up:true}:{down:true});q.slashes.length=0;await tick({[button]:true,down:!air});assert.equal(a.move?.name,name);const rows=[];for(let n=0;n<90&&a.move;n++){rows.push(observe(q));await tick();}d.variants[name]={rows,slash:q.slashes.slice()};}
 // Contact either side of the stock reach + opponent hurtbox half-width. No dashes or close-throw chord.
 for(const name of ['light','heavy'])for(const delta of [-.018,.018]){await reset(q,face,3);const half=(b.hurtbox().x1-b.hurtbox().x0)/2,gap=specs[name][5]*1.8288/1.78+half+delta;b.x=a.x+gap*face;const hp=b.hp;await tick({[specs[name][0]]:true});assert.equal(a.move?.name,name);let min=hp,first=null;for(let n=0;n<90&&a.move;n++){await tick();if(b.hp<min){min=b.hp;first??=a.mf;}}d.boundary.push({name,delta,gap,first,damage:hp-min});}
 await reset(q,face,1.6);const start=a.x,rand=Math.random;try{Math.random=()=>.4;m.disarm(a);}finally{Math.random=rand;}await tick();const drop=a.weaponDrop;assert.ok(drop);const sword=q.get(gearNames[0]);const geom=meshList(sword).map(x=>x.geometry);d.drop={x:drop.x,expectedX:start-face*2.6,z:drop.z,visible:observe(q).visible,disarmed:a.disarmed,exact:geom.length>0&&meshList(drop.mesh).length===geom.length&&geom.every(g=>meshList(drop.mesh).some(x=>x.geometry===g))};
 a.x=drop.x+face*.51;await tick();d.drop.outside=a.disarmed;a.x=drop.x+face*.49;await tick();d.drop.picked=!a.disarmed&&!a.weaponDrop&&!m.drops.length&&!drop.mesh.parent;d.drop.restored=observe(q).visible;
 await reset(q,face,.80);await tick({[back]:true},{A:true});for(let i=0;i<40;i++){await tick({[back]:true});if(a.state==='blockstun'){d.block=observe(q);break;}}
 return d;
 }finally{m.dispose();}}
const pw=246,ph=224;
function renderPanel(q,face,sequence,label){
 const {a,m,model,get}=q,cam=m.camera;cam.updateMatrixWorld(true);const shade=Buffer.alloc(pw*ph*3),depth=new Float32Array(pw*ph).fill(Infinity),mask=new Uint8Array(pw*ph);for(let y=0;y<ph;y++)for(let x=0;x<pw;x++){const i=(y*pw+x)*3;shade[i]=22+14*y/ph;shade[i+1]=28+15*y/ph;shade[i+2]=38+14*y/ph;}
 // A fixed metric crop around the fighter, from the *actual* game camera. No rotate-to-face, scale.x trick, re-posing or swapping hands for the second row.
 const shot=sequence==='horsearcher',cx=a.x+(shot?.56:.20)*face,cy=shot?1.20:1.00;
 const center=v(cx,cy,0).project(cam),vert=v(cx,cy+(shot?1.50:1.26),0).project(cam),px=ph/(2*(vert.y-center.y));
 const roots=[model,...m.projectiles.filter(p=>p.owner===a&&p.kind==='arrow').map(p=>p.mesh)];
 const sword=get('Held_Scimitar'),bow=get('Ranged_Yumi'),gears=[sword,bow,get('Nocked_Arrow'),get('Back_Quiver')];
 function owner(o){for(let node=o;node;node=node.parent){const i=gears.indexOf(node);if(i>=0)return 2+i;if(node===roots[1])return 6;}return 1;}
 const P=v(),Q=v(),B=v(),C=v(),N=v(),light=v(-.28,.76,.59).normalize();let textured=0;
 for(const o of roots.flatMap(meshList)){if(!visible(o)||o.material?.blending===T.AdditiveBlending)continue;
 const g=o.geometry,ix=g.index,attr=g.attributes.position,uv=g.attributes.uv,mat=o.material,im=mat.map?.source?.data,tag=owner(o),det=Math.sign(o.matrixWorld.determinant()),world=new Float32Array(attr.count*3),view=new Float32Array(attr.count*4);if(im?.rgb)textured++;
 for(let i=0;i<attr.count;i++){o.getVertexPosition(i,P).applyMatrix4(o.matrixWorld).toArray(world,i*3);Q.copy(P).applyMatrix4(cam.matrixWorldInverse);P.project(cam);const j=4*i;view[j]=pw/2+(P.x-center.x)*cam.aspect*px;view[j+1]=ph/2-(P.y-center.y)*px;view[j+2]=P.z;view[j+3]=-1/Q.z;}
 for(let n=0;n<(ix?.count??attr.count);n+=3){const i=ix?ix.getX(n):n,j=ix?ix.getX(n+1):n+1,k=ix?ix.getX(n+2):n+2;
 const ax=view[4*i],ay=view[4*i+1],bx=view[4*j],by=view[4*j+1],cx=view[4*k],cy=view[4*k+1],area=(bx-ax)*(cy-ay)-(by-ay)*(cx-ax);if(Math.abs(area)<1e-6)continue;
 // Pixels increase downwards. THREE reverses frontFace for reflected object matrices.
 const front=det*area<0;if((!front&&mat.side===T.FrontSide)||(front&&mat.side===T.BackSide))continue;
 P.fromArray(world,3*i);B.fromArray(world,3*j).sub(P);C.fromArray(world,3*k).sub(P);N.crossVectors(B,C).normalize().multiplyScalar(det*(front?1:-1));const illum=.83+.22*Math.max(-.15,N.dot(light));
 const loX=Math.max(0,Math.floor(Math.min(ax,bx,cx))),hiX=Math.min(pw-1,Math.ceil(Math.max(ax,bx,cx))),loY=Math.max(0,Math.floor(Math.min(ay,by,cy))),hiY=Math.min(ph-1,Math.ceil(Math.max(ay,by,cy)));
 const base=mat.color?.clone().convertLinearToSRGB().toArray()??[1,1,1];
 for(let y=loY;y<=hiY;y++)for(let x=loX;x<=hiX;x++){const dx=x+.5-ax,dy=y+.5-ay,wj=(dx*(cy-ay)-dy*(cx-ax))/area,wk=((bx-ax)*dy-(by-ay)*dx)/area,wi=1-wj-wk;if(wi<0||wj<0||wk<0)continue;const h=y*pw+x,z=wi*view[4*i+2]+wj*view[4*j+2]+wk*view[4*k+2];if(z>=depth[h])continue;
 let texel=-1;if(uv&&im?.rgb){const A=wi*view[4*i+3],B=wj*view[4*j+3],C=wk*view[4*k+3],D=A+B+C,u=(A*uv.getX(i)+B*uv.getX(j)+C*uv.getX(k))/D,v0=(A*uv.getY(i)+B*uv.getY(j)+C*uv.getY(k))/D;texel=3*((Math.min(511,Math.max(0,Math.floor(512*(mat.map.flipY?1-v0:v0)))))*512+Math.min(511,Math.max(0,Math.floor(512*u))));}
 depth[h]=z;mask[h]=tag;for(let c=0;c<3;c++)shade[h*3+c]=Math.min(255,Math.round((texel<0?255:im.rgb[texel+c])*base[c]*illum));}
 }}
 const counts=Array(7).fill(0);for(const t of mask)counts[t]++;assert.ok(textured&&counts[1]>850,'missing posed, textured body in CPU crop');if(visible(sword))assert.ok(counts[2]>=8,`blade completely occluded in ${sequence}/${face}/${label}`);if(visible(bow))assert.ok(counts[3]>=25,'bow not visible');if(label==='Release 14'||label==='Flight 18')assert.ok(counts[6]>=5,'released arrow mesh not visible');frames.push({face,sequence,label,counts,rgb:shade.toString('base64')});}
function sheets(){const script=`import base64,json,sys,os
from PIL import Image,ImageDraw,ImageFont
F=json.load(sys.stdin); out=sys.argv[1]; w,h=${pw},${ph}
def font(n):
 for name in ['arial.ttf','DejaVuSans.ttf']:
  try:return ImageFont.truetype(name,n)
  except OSError:pass
 return ImageFont.load_default()
for seq,title in [('light','Light  /  A'),('heavy','Heavy  /  C'),('horsearcher',"Horse-Archer's Shot  /  down, down-forward, forward + A")]:
 rows=[[p for p in F if p['sequence']==seq and p['face']==f] for f in [1,-1]]
 if not all(rows):continue
 margin=22; gutter=4; top=90; stride=h+52; paper=Image.new('RGB',(2*margin+len(rows[0])*(w+gutter)-gutter,top+2*stride+12),'#10151d'); d=ImageDraw.Draw(paper)
 d.text((margin,14),'TAMOTSU   /   '+title,font=font(27),fill='#edf0f4');d.text((margin,51),'Native Match  |  textured CPU mesh replay  |  stock camera crop  |  labels show simulation move frames',font=font(16),fill='#a7becb')
 for j,row in enumerate(rows):
  for i,p in enumerate(row):
   x=margin+i*(w+gutter);y=top+j*stride;img=Image.frombytes('RGB',(w,h),base64.b64decode(p['rgb']));paper.paste(img,(x,y));d.text((x+5,y+h+6),p['label'],fill='#f3d794',font=font(16));
   if not i:d.text((x+5,y+h+26),'Facing '+('right' if j==0 else 'left'),fill='#adbcc8',font=font(13))
 paper.save(os.path.join(out,seq+'-both-facings.png'))`;
 pillow(script,Buffer.from(JSON.stringify(frames)),[out]);}

const armed=[true,false,false,true],bowDraw=[false,true,true,true],bowReleased=[false,true,false,true];
const dist=(a,b)=>v(...a).distanceTo(v(...b)),rad=(a,b)=>v(...a).angleTo(v(...b));
const sr=(a,b)=>Math.abs(Math.atan2(a[0]*b[1]-a[1]*b[0],a[0]*b[0]+a[1]*b[1]));
function swordAction(face,name,act){const {rows,idle,settled}=act,[st,ac]=act.stats,contact=rows.slice(st+1,st+ac+1),load=rows.slice(0,st+1),recovery=rows.slice(st+ac+1);
 for(const r of [idle,...rows,settled]){assert.deepEqual(r.visible,armed);assert.ok(r.gripGap<.035,'scimitar mount left the right palm');}
 const apex=contact.reduce((b,r)=>(r.tip[0]-r.x)*face>(b.tip[0]-b.x)*face?r:b);const forward=(apex.tip[0]-apex.x)*face;
 // A pre-fix mount on the old hand thrust still swept a substantial angle, but its blade pointed BACK at contact. Neither a moving wrist nor a slash FX proves a cut.
 assert.ok(forward>.35 && contact.some(r=>r.screenRay[0]>.014),`${name}: blade never cuts toward opponent; forward tip ${forward.toFixed(3)}m, signed projected rays ${contact.map(r=>r.screenRay[0].toFixed(3))}`);
 assert.ok(load.some(l=>contact.some(c=>sr(l.screenRay,c.screenRay)>.48)),'missing visible startup-to-contact arc');
 const peak=contact.reduce((a,b)=>sr(idle.screenRay,a.screenRay)>sr(idle.screenRay,b.screenRay)?a:b);
 assert.ok(recovery.some(r=>rad(peak.heading,r.heading)>.32),'missing visible recovery from cut');assert.ok(rad(settled.heading,idle.heading)<.32,'blade never returned to guard');
 // Reject the historical straight arm even if someone rotates ONLY the weapon node. World, relative to anatomical striking shoulder, with facing applied only to X.
 const old={light:[.541880,-.107674,-.011689],medium:[.542319,-.240000,-.098430],heavy:[.588702,-.120377,-.018365]}[name];const p=rows[st+1].right;assert.ok(dist([face*p[0],p[1],p[2]],old)>.035,`${name}: attached art is still on the old straight thrust at first contact`);
}
for(const face of [1,-1])test(`native input replay, facing ${face}`,async t=>{const d=await replay(face),A=d.actions;
 await t.test('actual loaded body and four prop streams',()=>{paths.forEach((p,i)=>assert.equal(pins[prefix+p],expected[i],p));const q=fixture();try{gearNames.forEach((n,i)=>assert.deepEqual(meshKeys(q.get(n)),geometryKeys(i+1),n));assert.equal(q.get(gearNames[0]).parent.name,'RightHand');assert.equal(q.get(gearNames[1]).parent.name,'LeftHand');assert.equal(q.get(gearNames[3]).parent.name,'Spine2');}finally{q.m.dispose();}});
 await t.test('stock timing, hitboxes, damage and range boundary',()=>{for(const [name,[btn,st,ac,rc,dmg,end]] of Object.entries(specs)){const a=A[name];const want=[st,ac,rc,dmg,.15,end*1.8288/1.78];a.stats.forEach((x,i)=>near(x,want[i]));assert.deepEqual(a.rows.map(r=>r.mf),Array.from({length:st+ac+rc},(_,i)=>i));assert.equal(a.returned.state,'idle');assert.deepEqual(a.rows.filter(r=>r.active).map(r=>r.mf),Array.from({length:ac},(_,i)=>st+i+1));for(const r of a.rows.filter(r=>r.active)){near((face>0?r.hitbox.x1-r.x:r.x-r.hitbox.x0),want[5]);}assert.equal(a.minHP,1000);}
 for(const r of d.boundary){assert.equal(r.first,r.delta<0?specs[r.name][1]+1:null);near(r.damage,r.delta<0?specs[r.name][4]*.95/.98:0);}});
 for(const name of ['light','medium','heavy'])await t.test(name+' actual sword action through return',()=>{swordAction(face,name,A[name]);assert.deepEqual(A[name].slash,[[1,name,A[name].stats[0]+1]]);});
 await t.test('crouching and airborne cuts remain distinct from jumping kick',()=>{for(const [name,{rows,slash}] of Object.entries(d.variants)){const active=rows.filter(r=>r.active);assert.ok(active.length,name);for(const r of rows)assert.deepEqual(r.visible,armed);if(name==='jKick'){assert.deepEqual(slash,[]);continue;}assert.deepEqual(slash,[[1,name,active[0].mf]]);assert.ok(active.some(r=>(r.tip[0]-r.x)*face>.35&&r.screenRay[0]>.014),`${name}: no facing-correct cut`);}});
 await t.test('all four grounded kicks: stock striking arm, no blade attack or slash FX',()=>{for(const name of ['kick','heavyKick','crKick','sweep']){const a=A[name];assert.deepEqual(a.slash,[]);for(const r of a.rows)assert.deepEqual(r.visible,armed);const [st,ac]=a.stats;
 // The stock sweep turns the whole torso, so a weapon may turn WITH it. Do not count that as an independently authored slash.
 for(const [i,k] of [[st+1,0],[st+ac,1]]){const stock=name==='sweep'?[[-.050055,-.260663,-.038231],[.002718,-.270992,.127820]][k]:[-.103111,-.330022,.305922],arm=a.rows[i].right;assert.ok(dist(stock,[arm[0]*face,arm[1],arm[2]])<.03,`${name} mf${i}: wrong striking arm`);} }});
 await t.test('bow exclusive to Horse-Archer; nock → authored projectile → primary',()=>{const a=A.horsearcher;assert.deepEqual(a.stats.slice(0,4),[14,1,18,0]);assert.deepEqual(a.idle.visible,armed);assert.deepEqual(a.rows.map(r=>r.mf),Array.from({length:33},(_,i)=>i));assert.deepEqual(a.returned.visible,armed);assert.deepEqual(a.settled.visible,armed);for(const r of A.bartercoin.rows)assert.deepEqual(r.visible,armed);
 for(const r of a.rows){assert.deepEqual(r.visible,r.mf<14?bowDraw:bowReleased);if(r.mf<14){assert.ok(!r.flight);assert.ok(dist(r.nock,r.palm)<.012,'arrow nock left string hand');continue;}
 const f=r.flight;assert.ok(f?.authored&&f.visualArrow&&f.forward>.95,'not the facing-correct authored flight shaft');assert.equal(f.dmg,75);near(f.vx,face*14/60);near(f.x,r.x+face*(.6+(r.mf-13)*14/60));near(f.y,1.2*1.8288/1.78);near(f.z,0);assert.equal(f.life,97-r.mf);[f.x,f.y,f.z+.3].forEach((x,i)=>near(f.world[i],x));}
 assert.ok(dist(a.rows[13].nock,a.rows[14].flight.nock)<.01,'released visual jumped away from prior nock');near(1000-a.minHP,75*.95/.98);const trail=[...a.rows,...a.afterMove].filter(r=>r.flight);assert.ok(trail.length>19&&a.afterMove.some(r=>r.flight)&&!a.afterMove.at(-1).flight,'flight was not followed through actual impact/removal');trail.forEach((r,i)=>{const f=r.flight;near(f.x,trail[0].flight.x+i*face*14/60);assert.equal(f.life,83-i);});assert.equal(a.hitFrame,14+trail.length,'arrow target contact frame');});
 await t.test('real blockstun keeps primary weapon, not yumi',()=>{assert.ok(d.block);assert.deepEqual(d.block.visible,armed);});
 await t.test('stock disarm scatter, 0.5m pickup boundary and exact dropped mesh',()=>{const x=d.drop;near(x.x,x.expectedX);near(x.z,0);assert.ok(x.exact&&x.disarmed&&x.outside&&x.picked);assert.deepEqual(x.visible,[false,false,false,true]);assert.deepEqual(x.restored,armed);});
});
test('native arena reflection maps X only; right hand and bow stay anatomical',()=>{for(const name of [...Object.keys(specs),'horsearcher']){const a=runs[1].actions[name].rows,b=runs[-1].actions[name].rows;assert.equal(a.length,b.length);for(const [i,r] of a.entries())for(const k of ['tip','grip','palm',...(r.nock?['nock']:[])]){const p=r[k],q=b[i][k];assert.ok(p&&q,k);assert.ok(dist([-p[0],p[1],p[2]],q)<.002,`${k} ${name} mf${i} not an arena X reflection`);}}});
import {after} from 'node:test';after(()=>{if(out){writeFileSync(join(out,'replay.json'),JSON.stringify({pins,runs,panels:frames.map(({rgb,...rest})=>rest)}));sheets();}});

