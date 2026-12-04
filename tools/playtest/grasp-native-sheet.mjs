// CPU evidence: solid diagnostic colors, actual posed/mounted triangles and depth test.
// Identical fixed orthographic side framing in all panels, no texture or browser claim.
import {crc32,deflateSync} from 'node:zlib';
import {mkdirSync,writeFileSync} from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
const W=300,H=203;
function png(rgb){
  const len=n=>{const b=Buffer.alloc(4);b.writeUInt32BE(n);return b;};
  const chunk=(name,data)=>{const body=Buffer.concat([Buffer.from(name),data]);return Buffer.concat([len(data.length),body,len(crc32(body))]);};
  const raw=Buffer.alloc(H*(W*3+1));for(let y=0;y<H;y++)rgb.copy(raw,y*(W*3+1)+1,y*W*3,(y+1)*W*3);
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',Buffer.concat([len(W),len(H),Buffer.from([8,2,0,0,0])])),chunk('IDAT',deflateSync(raw)),chunk('IEND',Buffer.alloc(0))]);
}
export function capture(T,m){
  const rgb=Buffer.alloc(W*H*3),depth=new Float32Array(W*H).fill(-Infinity),v=new T.Vector3();
  for(let p=0;p<W*H;p++){const c=Math.floor(p/W)>=H-10?38:23;rgb.set([c,c+4,c+12],p*3);}
  const center=(m.f[0].x+m.f[1].x)*.5;
  for(const [side,s] of m.sprites.entries())s.model.traverseVisible(mesh=>{
    if(!mesh.isMesh)return;const g=mesh.geometry,{position,skinIndex,skinWeight}=g.attributes,idx=g.index;
    const P=new Float32Array(position.count*3), hand=new Float32Array(position.count);
    for(let i=0;i<position.count;i++){
      mesh.getVertexPosition(i,v).applyMatrix4(mesh.matrixWorld);assertFinite(v);
      P.set([W/2+(v.x-center)*72,H-11-v.y*72+v.z*5,v.z+.065*v.y],3*i);
      for(let k=0;skinIndex&&k<4;k++)if(/^Left(ForeArm|Hand)/.test(mesh.skeleton.bones[skinIndex.getComponent(i,k)].name))hand[i]+=skinWeight.getComponent(i,k);
    }
    for(let i=0;i<(idx?.count??position.count);i+=3){
      const a=idx?idx.getX(i):i,b=idx?idx.getX(i+1):i+1,c=idx?idx.getX(i+2):i+2;
      const x=P[3*a],y=P[3*a+1],z=P[3*a+2],bx=P[3*b]-x,by=P[3*b+1]-y,bz=P[3*b+2]-z,cx=P[3*c]-x,cy=P[3*c+1]-y,cz=P[3*c+2]-z;
      const area=bx*cy-by*cx;if(Math.abs(area)<1e-7)continue;
      const nx=(by*cz-bz*cy)*72,ny=(bz*cx-bx*cz)*72;
      const shade=.45+.55*Math.abs((area+.42*ny-.25*nx)/(Math.hypot(nx,ny,area)*1.12));
      const lead=hand[a]+hand[b]+hand[c]>1.5,color=!skinIndex?[188,194,191]:side?(lead?[255,194,108]:[198,107,65]):(lead?[133,242,255]:[75,155,194]);
      for(let j=Math.max(0,Math.floor(Math.min(y,y+by,y+cy)));j<=Math.min(H-1,Math.ceil(Math.max(y,y+by,y+cy)));j++)for(let k=Math.max(0,Math.floor(Math.min(x,x+bx,x+cx)));k<=Math.min(W-1,Math.ceil(Math.max(x,x+bx,x+cx)));k++){
        const u=((k+.5-x)*cy-(j+.5-y)*cx)/area,w=(bx*(j+.5-y)-by*(k+.5-x))/area;if(u<0||w<0||u+w>1)continue;
        const p=j*W+k,d=z+u*bz+w*cz;if(d<=depth[p])continue;depth[p]=d;for(let j=0;j<3;j++)rgb[3*p+j]=color[j]*shade;
      }
    }
  });return png(rgb);
}
function assertFinite(v){if(!Number.isFinite(v.x+v.y+v.z))throw Error('nonfinite skinned or equipment vertex');}
export function writeSheet(dir,id,rival,rows){
  const rel=path.relative(fileURLToPath(new URL('../../',import.meta.url)),path.resolve(dir));
  if(!(rel==='..'||rel.startsWith('..'+path.sep)||path.isAbsolute(rel)))throw Error('Evidence must be outside checkout');
  mkdirSync(dir,{recursive:true});const cols=rows[0].frames.length,head=56;
  let s=`<svg xmlns="http://www.w3.org/2000/svg" width="${cols*W}" height="${head+rows.length*(H+39)}"><rect width="100%" height="100%" fill="#171b23"/><g font-family="sans-serif" fill="#fff"><text x="10" y="23" font-size="18">${id} (blue) vs ${rival} (orange) — installed Match.step</text><text x="10" y="44" font-size="12">CPU triangle render • brighter forearms/hands = anatomical left • gear gray • fixed scale • diagnostic colors, not game shaders</text>`;
  for(const [r,row] of rows.entries()){const y=head+r*(H+39);s+=`<text x="6" y="${y+13}" font-size="13">${row.title}</text>`;
    row.frames.forEach(([label,png],c)=>{s+=`<image x="${c*W}" y="${y+17}" width="${W}" height="${H}" href="data:image/png;base64,${png.toString('base64')}"/><text x="${c*W+6}" y="${y+H+32}" font-size="12">${label}</text>`;});}
  writeFileSync(path.join(dir,id+'.svg'),s+'</g></svg>');
}
