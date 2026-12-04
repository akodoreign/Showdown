// Orthographic CPU witness for frontmost posed garment triangles, not texture or WebGL QA.
import assert from 'node:assert/strict';
import {crc32,deflateSync} from 'node:zlib';
export const upper=s=>/(torso|top|kimono|haori|robe|cuirass|jacket|tunic|chest.lamellar)/i.test(s);
export const lower=s=>/(lower|hakama|skirt|trousers|pants|loincloth)/i.test(s);
const W=168,H=176,colors=[[24,28,38],[129,135,146],[76,183,173],[242,177,84],[156,122,194],[202,205,208]];
function png(rgb){const n=x=>{const b=Buffer.alloc(4);b.writeUInt32BE(x);return b;};const chunk=(k,d)=>{const b=Buffer.concat([Buffer.from(k),d]);return Buffer.concat([n(d.length),b,n(crc32(b))]);};
  const scan=Buffer.alloc(H*(1+3*W));for(let y=0;y<H;y++)rgb.copy(scan,y*(1+W*3)+1,y*W*3,(y+1)*W*3);
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',Buffer.concat([n(W),n(H),Buffer.from([8,2,0,0,0])])),chunk('IDAT',deflateSync(scan)),chunk('IEND',Buffer.alloc(0))]);}
export function coverage(T,actor,height,image=false){
  const {f}=actor,depth=new Float32Array(W*H).fill(-Infinity),owner=new Uint8Array(W*H),shade=image?new Float32Array(W*H):null;
  const v=new T.Vector3(),scale=H*.80/height,dx=.72*f.facing,dz=Math.sqrt(1-dx*dx),tilt=.07;
  actor.root.traverseVisible(mesh=>{if(!mesh.isMesh)return;const g=mesh.geometry,a=g.attributes.position,idx=g.index;
    const slot=mesh.userData.wardrobeSlot,kind=slot?(upper(slot)?2:lower(slot)?3:4):mesh.name==='Body_Base'?1:5;
    const pts=new Float32Array(a.count*3);for(let i=0;i<a.count;i++){
      mesh.getVertexPosition(i,v).applyMatrix4(mesh.matrixWorld);assert(Number.isFinite(v.x+v.y+v.z),mesh.name+' nonfinite posed vertex');
      const x=v.x-f.x,z=v.z-f.z,d=dx*x+dz*z;pts[3*i]=W/2+scale*(dz*x-dx*z);pts[3*i+1]=H*.92-scale*(v.y-tilt*d);pts[3*i+2]=d+tilt*v.y;
    }
    const winding=mesh.matrixWorld.determinant()<0?-1:1;
    const count=idx?.count??a.count;const groups=Array.isArray(mesh.material)?g.groups:[{start:0,count,materialIndex:0}];
    for(const group of groups){const mat=Array.isArray(mesh.material)?mesh.material[group.materialIndex]:mesh.material;
      if(!mat.visible||!mat.colorWrite||mat.opacity<=0)continue;
      for(let i=group.start;i<group.start+group.count;i+=3){const a=3*(idx?idx.getX(i):i),b=3*(idx?idx.getX(i+1):i+1),c=3*(idx?idx.getX(i+2):i+2);
        const x=pts[a],y=pts[a+1],z=pts[a+2],bx=pts[b]-x,by=pts[b+1]-y,bz=pts[b+2]-z,cx=pts[c]-x,cy=pts[c+1]-y,cz=pts[c+2]-z;
        const area=bx*cy-by*cx;if(Math.abs(area)<1e-7||(mat.side===T.FrontSide&&area*winding>=0)||(mat.side===T.BackSide&&area*winding<=0))continue;
        const lum=image ? .55+.45*Math.abs(area/Math.hypot(area,(by*cz-bz*cy)*scale,(bz*cx-bx*cz)*scale)):0;
        const maxX=Math.min(W-1,Math.ceil(Math.max(x,x+bx,x+cx))),maxY=Math.min(H-1,Math.ceil(Math.max(y,y+by,y+cy)));
        for(let yy=Math.max(0,Math.floor(Math.min(y,y+by,y+cy)));yy<=maxY;yy++)for(let xx=Math.max(0,Math.floor(Math.min(x,x+bx,x+cx)));xx<=maxX;xx++){
          const u=((xx+.5-x)*cy-(yy+.5-y)*cx)/area,w=(bx*(yy+.5-y)-by*(xx+.5-x))/area;if(u<0||w<0||u+w>1)continue;
          const j=yy*W+xx,d=z+u*bz+w*cz;if(d<=depth[j])continue;depth[j]=d;owner[j]=kind;if(shade)shade[j]=lum;
        }
      }
    }
  });
  const counts=[0,0,0,0,0,0],rgb=image?Buffer.alloc(W*H*3):null;for(const [i,k] of owner.entries()){counts[k]++;if(rgb)for(let c=0;c<3;c++)rgb[3*i+c]=colors[k][c]*(k?shade[i]:1);}
  return {upper:counts[2],lower:counts[3],png:image?png(rgb):undefined};
}
