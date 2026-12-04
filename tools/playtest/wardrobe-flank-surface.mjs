import assert from 'node:assert/strict';
import {deflateSync,crc32} from 'node:zlib';
export function relation(skin,cloth,geometry){if(cloth>skin+.00015)return 'covered';if(cloth>=skin-.00015)return 'contact';if(geometry>=skin-.00015)return 'alpha';return geometry===-Infinity?'open':'behind';}
export const W=88,H=88;
const core=/torso|(^|-)top$|hakama|lower.garment|inner.wrap|inner.crossed.wrap|wrap.underlayer|side.waist.panel/i;
const fabric=s=>core.test(s)||/sleeve|mantle|cape|apron|cowl|stole|hood|scarf|yoke|hem.panel/i.test(s);
export const layerKind=s=>core.test(s)?'core':fabric(s)?'fabric':'outfit';
const depth=()=>new Float32Array(W*H).fill(-Infinity);
export function png(rgb,w,h){const n=x=>{const b=Buffer.alloc(4);b.writeUInt32BE(x);return b;};const chunk=(k,d)=>{const b=Buffer.concat([Buffer.from(k),d]);return Buffer.concat([n(d.length),b,n(crc32(b))]);};const rows=Buffer.alloc(h*(1+3*w));for(let y=0;y<h;y++)rgb.copy(rows,y*(1+3*w)+1,y*w*3,(y+1)*w*3);return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',Buffer.concat([n(w),n(h),Buffer.from([8,2,0,0,0])])),chunk('IDAT',deflateSync(rows)),chunk('IEND',Buffer.alloc(0))]);}
export function prepared(T,actor){
 const body=actor.model.getObjectByName('Body_Base'),sk=body.skeleton,idx=n=>{const i=sk.bones.findIndex(b=>b.name===n);assert(i>=0,n);return i;};
 const v=()=>new T.Vector3(),bind=n=>v().setFromMatrixPosition(sk.boneInverses[idx(n)].clone().invert()).applyMatrix4(body.bindMatrix.clone().invert());
 const hip=bind('Hips'),sp=bind('Spine1'),L=bind('LeftUpLeg'),R=bind('RightUpLeg');assert(L.x>R.x&&sp.y>hip.y,'unsupported bind axes');
 const low=hip.y-.09*(sp.y-hip.y),hi=sp.y+.10*(sp.y-hip.y), lateral=(L.x-R.x)*.34;
 const bone=n=>sk.bones[idx(n)].getWorldPosition(v());const origin=bone('Hips').lerp(bone('Spine1'),.5),axis=bone('LeftUpLeg').sub(bone('RightUpLeg'));axis.y=0;axis.normalize();
 const chest=bone('LeftShoulder').sub(bone('RightShoulder'));const twist=Math.atan2(axis.x*chest.z-axis.z*chest.x,axis.x*chest.x+axis.z*chest.z)*180/Math.PI;
 const list=[];actor.model.traverseVisible(mesh=>{if(!mesh.isMesh)return;const g=mesh.geometry,a=g.attributes.position,slot=mesh.userData.wardrobeSlot,pos=new Float32Array(a.count*3),v0=v();
 for(let i=0;i<a.count;i++){mesh.getVertexPosition(i,v0).applyMatrix4(mesh.matrixWorld);v0.toArray(pos,i*3);} const isBody=mesh===body;let weights;
 if(isBody){weights=new Float32Array(a.count);for(let i=0;i<a.count;i++)for(let k=0;k<4;k++){const j=g.attributes.skinIndex.getComponent(i,k);if(/^(Hips|Spine[12]?|LeftUpLeg|RightUpLeg)$/.test(sk.bones[j].name))weights[i]+=g.attributes.skinWeight.getComponent(i,k);}}
 list.push({mesh,g,pos,kind:isBody?'body':slot?layerKind(slot):'gear',weights,sign:Math.sign(mesh.matrixWorld.determinant())});});
 return {list,origin,axis,twist,gate:{hipX:hip.x,low,hi,lateral},scale:H/(bone('Hips').distanceTo(bone('Spine1'))*2.1)};
}
export function screen(T,frame,side,degrees=0){const {list,gate,origin,axis,scale}=frame,rad=degrees*Math.PI/180,dx=(axis.x*Math.cos(rad)-axis.z*Math.sin(rad))*side,dz=(axis.z*Math.cos(rad)+axis.x*Math.sin(rad))*side;
 const upperBand=depth(),lowerBand=depth();
 const mask=depth(),body=depth(),layers=Object.fromEntries(['core','fabric','outfit','gear'].map(k=>[k,{z:depth(),geo:depth(),unknown:depth()}]));const tri=new Int32Array(W*H),ref=new Float32Array(W*H*3),owner=new Int32Array(W*H).fill(-1),nearest=depth();
 for(const [mi,{mesh,g,pos,kind,weights,sign}] of list.entries()){
 const att=g.attributes.position,idx=g.index?.array,pts=new Float32Array(pos.length),count=idx?.length??att.count;
 for(let i=0;i<pos.length;i+=3){const x=pos[i]-origin.x,z=pos[i+2]-origin.z;pts[i]=W/2+scale*(dz*x-dx*z);pts[i+1]=H/2-scale*(pos[i+1]-origin.y);pts[i+2]=x*dx+z*dz;}
 const groups=Array.isArray(mesh.material)?g.groups:[{start:0,count,materialIndex:0}];for(const gr of groups){const mat=Array.isArray(mesh.material)?mesh.material[gr.materialIndex]:mesh.material;if(!mat?.visible||!mat.colorWrite||mat.opacity<=0)continue;
 const tex=mat.map,img=tex?.image,uncertain=mat.transparent||!!mat.alphaMap||(mat.alphaTest>0&&tex&&!img?.alpha);const uv=g.attributes.uv;
 for(let t=Math.max(gr.start,g.drawRange.start);t<Math.min(count,gr.start+gr.count,g.drawRange.start+g.drawRange.count);t+=3){const A=idx?idx[t]:t,B=idx?idx[t+1]:t+1,C=idx?idx[t+2]:t+2,a=3*A,b=3*B,c=3*C;
 const x=pts[a],y=pts[a+1],z=pts[a+2],bx=pts[b]-x,by=pts[b+1]-y,cx=pts[c]-x,cy=pts[c+1]-y,ar=bx*cy-by*cx;
 if(Math.abs(ar)<1e-6||(mat.side===T.FrontSide&&ar*sign>=0)||(mat.side===T.BackSide&&ar*sign<=0))continue;
 const x0=Math.max(0,Math.ceil(Math.min(x,x+bx,x+cx)-.5)),x1=Math.min(W-1,Math.floor(Math.max(x,x+bx,x+cx)-.5)),y0=Math.max(0,Math.ceil(Math.min(y,y+by,y+cy)-.5)),y1=Math.min(H-1,Math.floor(Math.max(y,y+by,y+cy)-.5));
 for(let yy=y0;yy<=y1;yy++)for(let xx=x0;xx<=x1;xx++){const u=((xx+.5-x)*cy-(yy+.5-y)*cx)/ar,w=(bx*(yy+.5-y)-by*(xx+.5-x))/ar,h=1-u-w;if(h<0||u<0||w<0)continue;
 const j=yy*W+xx,d=h*z+u*pts[b+2]+w*pts[c+2];if(kind==='body'){if(d>body[j])body[j]=d;
 if(d<=mask[j]||h*weights[A]+u*weights[B]+w*weights[C]<.72)continue;const rx=h*att.getX(A)+u*att.getX(B)+w*att.getX(C),ry=h*att.getY(A)+u*att.getY(B)+w*att.getY(C);if((rx-gate.hipX)*side<gate.lateral||ry<gate.low||ry>gate.hi)continue;
 mask[j]=d;tri[j]=t/3;ref[3*j]=rx;ref[3*j+1]=ry;ref[3*j+2]=h*att.getZ(A)+u*att.getZ(B)+w*att.getZ(C);continue;}
 const l=layers[kind];if(d>l.geo[j])l.geo[j]=d;if(uncertain){if(d>l.unknown[j])l.unknown[j]=d;continue;}
 if(mat.alphaTest>0){let alpha=mat.opacity;if(tex){const v=new T.Vector2(h*uv.getX(A)+u*uv.getX(B)+w*uv.getX(C),h*uv.getY(A)+u*uv.getY(B)+w*uv.getY(C));tex.transformUv(v);alpha*=img.alpha[Math.min(img.height-1,Math.floor(v.y*img.height))*img.width+Math.min(img.width-1,Math.floor(v.x*img.width))]/255;}if(alpha<mat.alphaTest)continue;}
 const slot=mesh.userData.wardrobeSlot??'';
 if(/torso|(^|-)top$|inner.wrap|inner.crossed.wrap|wrap.underlayer/i.test(slot)&&d>upperBand[j])upperBand[j]=d;
 if(/lower.garment|hakama|belt|obi|waist.retainer/i.test(slot)&&d>lowerBand[j])lowerBand[j]=d;
 if(d>l.z[j])l.z[j]=d;if(d>nearest[j]){nearest[j]=d;owner[j]=mi;}
 }}}}
 const rgb=Buffer.alloc(W*H*3*3),counts={target:0,bodyOccluded:0,visible:0,isolated:{},clothOnly:{},dressed:{}};let witness=null;const active=new Uint8Array(W*H);const add=(o,k)=>o[k]=(o[k]??0)+1;
 for(let j=0;j<mask.length;j++){
 const s=mask[j],core=layers.core,cloth=layers.fabric,other=layers.outfit,gear=layers.gear,occluded=body[j]>s+.00015;
 const evaluate=(...ls)=>{const z=Math.max(...ls.map(l=>l.z[j])),geo=Math.max(...ls.map(l=>l.geo[j]));return z<s+.00015&&ls.some(l=>l.unknown[j]>=s-.00015)?'unknown-alpha':relation(s,z,geo);};let I=null,C=null,F=null;
 if(s!==-Infinity){counts.target++;I=evaluate(core);add(counts.isolated,I);occluded?counts.bodyOccluded++:counts.visible++;if(!occluded){C=evaluate(core,cloth);F=evaluate(core,cloth,other,gear);add(counts.clothOnly,C);add(counts.dressed,F);if(['open','behind','alpha'].includes(F))active[j]=1;}}
 const color=(v,back)=>v==='covered'?[38,150,141]:v==='contact'?[223,169,48]:v==='open'?[254,70,95]:v==='behind'?[245,113,38]:v==='alpha'?[220,65,195]:v==='unknown-alpha'?[255,255,30]:back;
 const base=body[j]===-Infinity?[21,25,33]:[102,100,107];const cols=[color(I,base),color(C,Math.max(core.z[j],cloth.z[j])>body[j]?[37,95,99]:base),color(F,nearest[j]>body[j]?[55,98,107]:base)];const x=j%W,y=Math.floor(j/W);for(let k=0;k<3;k++)for(let c=0;c<3;c++)rgb[(y*3*W+k*W+x)*3+c]=cols[k][c];}
 let largest=0;for(let j=0;j<active.length;j++){if(!active[j])continue;const q=[j];active[j]=0;for(let a=0;a<q.length;a++){const p=q[a],x=p%W;for(const n of [x?p-1:-1,x<W-1?p+1:-1,p-W,p+W])if(n>=0&&active[n]){active[n]=0;q.push(n);}}if(q.length<=largest)continue;largest=q.length;const k=q[Math.floor(q.length/2)],mi=owner[k];witness={pixel:[k%W,Math.floor(k/W)],bodyTriangle:tri[k],bindXYZ:[...ref.slice(3*k,3*k+3)],nearestDressedMesh:mi<0?null:list[mi].mesh.name,skinMinusDressedDepth:mi<0?null:mask[k]-nearest[k]};}
 // Near-contour background vertically bracketed by actual top and bottom/obi.
 // Not a tear classifier: normal negative space can meet this test too.
 let bracketed=0,bracketPixel=null;for(let y=2;y<H-2;y++)for(let x=2;x<W-2;x++){const j=y*W+x;if(body[j]!==-Infinity||nearest[j]!==-Infinity)continue;
 if(![j-1,j+1,j-W,j+W,j-2,j+2,j-2*W,j+2*W].some(k=>mask[k]!==-Infinity))continue;
 let up=false,lo=false;for(let n=1;n<=12;n++){if(y-n>=0&&upperBand[j-n*W]>-Infinity)up=true;if(y+n<H&&lowerBand[j+n*W]>-Infinity)lo=true;}
 if(up&&lo){bracketed++;bracketPixel??=[x,y];const o=(y*3*W+2*W+x)*3;rgb[o]=95;rgb[o+1]=144;rgb[o+2]=255;}}
 return {counts,largest,witness,bracketed,bracketPixel,rgb,camera:{origin:origin.toArray(),toward:[dx,0,dz],pixelsPerWorldUnit:scale}};
}
