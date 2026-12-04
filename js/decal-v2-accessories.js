import * as T from 'three';
const root=new URL('../art/True3d/decal-v2/accessories/',import.meta.url);
let library;
const data=()=>library??=fetch(new URL('fits.json',root)).then(r=>{
  if(!r.ok)throw Error('missing accessory fit manifest');return r.json();
}).then(r=>{if(r.version!==1)throw Error('unknown accessory fit manifest');return r.looks;}).catch(e=>{library=undefined;throw e;});
// Accessory options are bound to a specific equipped wardrobe package.
export function selectAccessoryDecals(looks,look,choice) {
  const rows=looks[look]??[];
  if(choice!=null && choice!=='auto')return rows.filter(row=>row.id===choice);
  const seen=new Set();
  return rows.filter(row=>!seen.has(row.site)&&seen.add(row.site));
}
// Texture ownership follows the loadFighters result, not a template or actor.
export function createAccessoryDecalCache(){
  const requests=new Map();let disposed=false;
  function image(name,atlas){
    if(!requests.has(name))requests.set(name,(async()=>{
      const reply=await fetch(new URL(name,root));if(!reply.ok)throw Error('missing accessory asset '+name);
      const bitmap=await createImageBitmap(await reply.blob(),{colorSpaceConversion:'none',premultiplyAlpha:'none'});
      if(disposed){bitmap.close();throw Error('expired accessory cache');}
      const t=new T.Texture(bitmap);t.flipY=false;t.generateMipmaps=false;
      t.minFilter=t.magFilter=atlas?T.LinearFilter:T.NearestFilter;
      t.colorSpace=atlas?T.SRGBColorSpace:T.NoColorSpace;t.needsUpdate=true;return t;
    })().catch(e=>{requests.delete(name);throw e;}));
    return requests.get(name);
  }
  return {
    async load(def,wardrobe){
      const query=new URLSearchParams(globalThis.location?.search??'');
      const choice=def?.accessoryDecals??def?.decals??query.get('accessoryDecal')??query.get('decal')??'auto';
      if(!wardrobe||!(choice==='auto'||/^SDV2-[WLMF]0[1-8]$/.test(choice)))return [];
      try{
        const picks=selectAccessoryDecals(await data(),wardrobe.fighter+'/'+wardrobe.row.id,choice).filter(fit=>fit.glb===wardrobe.row.sha256);
        return await Promise.all(picks.map(async row=>{
          const [atlas,fitTexture]=await Promise.all([image(row.sheet,true),image(row.fitFile,false)]);
          return {...row,atlas,fitTexture};
        }));
      }catch{return [];}
    },
    dispose(){
      if(disposed)return;disposed=true;
      for(const req of requests.values())req.then(t=>{t.dispose();t.image.close();},()=>{});
      requests.clear();
    },
  };
}

const vert='varying vec3 sdAccRest;\n';
const frag=vert+'uniform float sdAccVisible;\n';
const v3=a=>new T.Vector3(...a),v4=a=>new T.Vector4(...a);
function addFit(row,i,shader){
  const s='sdAcc'+i, p=row.p;
  const fit={
    Atlas:['sampler2D',row.atlas],Table:['sampler2D',row.fitTexture],
    Origin:['vec3',v3(p.origin)],Right:['vec3',v3(p.right)],Up:['vec3',v3(p.up)],Forward:['vec3',v3(p.forward)],
    Pixels:['float',320/p.w],Rect:['vec4',v4(row.xywh)],Turn:['vec2',new T.Vector2(...row.rotation)],
    Crop:['vec4',v4(row.fit)],Ink:['vec4',v4(row.atlasFit)],Depth:['vec3',v3(row.depth)],Opacity:['float',row.opacity],
  };
  const declarations=Object.entries(fit).map(([key,[type,value]])=>{
    shader.uniforms[s+key]={value};return `uniform ${type} ${s}${key};\n`;
  }).join('');
  const composite=`if(sdAccVisible>0.0){
    vec3 d=sdAccRest-${s}Origin;
    vec2 px=vec2(160.0,120.0)+${s}Pixels*vec2(dot(d,${s}Right),-dot(d,${s}Up));
    vec2 tc=(px-${s}Crop.xy)/${s}Crop.zw;
    if(all(greaterThanEqual(tc,vec2(0.0)))&&all(lessThan(tc,vec2(1.0)))){
      vec4 gate=texture2D(${s}Table,tc);
      float depth=${s}Depth.x+dot(gate.rg,vec2(65280.0,255.0))*(${s}Depth.y/65535.0);
      if(gate.b>0.0&&abs(dot(d,${s}Forward)-depth)<=${s}Depth.z){
        vec2 dp=px-${s}Rect.xy;
        vec2 xy=vec2(dot(${s}Turn,dp),dot(vec2(-${s}Turn.y,${s}Turn.x),dp))/${s}Rect.zw+0.5;
        if(all(greaterThanEqual(xy,vec2(0.0)))&&all(lessThanEqual(xy,vec2(1.0)))){
          vec4 ink=texture2D(${s}Atlas,${s}Ink.xy+xy*${s}Ink.zw);
          diffuseColor.rgb = mix(diffuseColor.rgb,ink.rgb,ink.a*gate.b*${s}Opacity*sdAccVisible);
        }
      }
    }
  }\n`;
  return {declarations,composite};
}

// Bind-space projection before morph/skin; stock channels other than base RGB,
// topology, UVs, and the actor's attachment are not changed.
export function mountAccessoryDecals(holder,rows,scale,source){
  const owned=[],visible={value:1};
  if(holder&&Number.isFinite(scale)&&scale>0)for(const mesh of holder.children){
    const picks=rows.filter(r=>r.slot===mesh.userData.wardrobeSlot&&r.meshes.includes(mesh.userData.sourceMesh));
    const stock=mesh.material;if(!picks.length||!stock?.isMeshStandardMaterial)continue;
    const live=mesh.geometry.attributes.position;
    const bind=source?.getObjectByName(mesh.userData.sourceMesh)?.geometry?.attributes.position;
    // Sidecars may translate worn pieces (e.g. Rensei's ribbon). Reuse
    // source vertex correspondence, not the corrected visible positions.
    if(source&&bind?.count!==live.count)continue;
    if(!mesh.geometry.hasAttribute('sdAccBindPosition')){
      const original=new Float32Array(live.count*3), src=bind??live, amount=bind?1:1/scale;
      for(let i=0;i<src.count;i++){
        original[3*i]=src.getX(i)*amount;original[3*i+1]=src.getY(i)*amount;original[3*i+2]=src.getZ(i)*amount;
      }
      // Leave the inert buffer on the owned geometry; its normal dispose
      // path releases the renderer allocation even after the layer is off.
      mesh.geometry.setAttribute('sdAccBindPosition',new T.BufferAttribute(original,3));
    }
    const material=stock.clone(), key=stock.customProgramCacheKey();
    material.customProgramCacheKey=()=>`${key}|sd-v2-accessories:${picks.length}`;
    material.onBeforeRender=function(...args){stock.onBeforeRender.apply(this,args);};
    material.onBeforeCompile=(shader,renderer)=>{
      stock.onBeforeCompile.call(material,shader,renderer);
      shader.uniforms.sdAccVisible=visible;
      shader.vertexShader=vert+'attribute vec3 sdAccBindPosition;\n'+shader.vertexShader.replace('#include <begin_vertex>',
        '#include <begin_vertex>\nsdAccRest=sdAccBindPosition;');
      const code=picks.map((row,i)=>addFit(row,i,shader));
      shader.fragmentShader=frag+code.map(x=>x.declarations).join('')+shader.fragmentShader.replace('#include <map_fragment>',
        '#include <map_fragment>\n'+code.map(x=>x.composite).join(''));
    };
    mesh.material=material;mesh.userData.accessoryDecalV2=picks.map(row=>row.id);
    owned.push({mesh,material,stock});
  }
  const release=()=>{for(const {mesh,material,stock} of owned.splice(0)){
    if(mesh.material===material)mesh.material=stock;
    delete mesh.userData.accessoryDecalV2;material.dispose();
  }};
  release.setVisible=on=>{visible.value=on?1:0;};
  release.meshes=owned.map(x=>x.mesh);return release;
}

