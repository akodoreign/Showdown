// Reapply Sachiko's authored Heavy keys after rebuilding the local motion pack.
// No runtime hook: --apply changes only the two rotation value arrays in the clip.
import fs from 'node:fs';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {Quaternion} from '../vendor/three.module.js';
const file = new URL('../js/anim/local-motions-pack/great-sword--great-sword-slash/sachiko.json',import.meta.url);
const sha = text => createHash('sha256').update(text).digest('hex');
const raw = fs.readFileSync(file,'utf8'), input=sha(raw);
const stock='b19b4a215c67bf4558b8496c4d008c38213007c189be1323ef15750acfb7b362';
const edited='7b49137e98dfbea588357adbf95391c24fa627e89c0b21acf3f8a61d266ba9a1';
// The approved waist and high-finish release supersedes this first-pass rekey.
const approved='4a751e8f1e39d4402fa78de819024496fa953c81d35cb354d5310ad7dfbfa4e4';
const forwardGaze='93a50aa30de2782e56d323d60ce03df1dc636f34e945257f7cf863bbb55f889d';
if(input===edited || input===approved || input===forwardGaze){console.log('Already authored:',input);process.exit(0);}
assert.equal(input,stock,'Unrecognized animation; inspect before reauthoring');
const data=JSON.parse(raw), tracks=['Spine','Spine1','Spine2'].map(n=>data.clip.tracks.find(t=>t.name===n+'.quaternion'));
const [lower,middle,upper]=tracks;
assert.deepEqual(lower.times,middle.times);assert.deepEqual(lower.times,upper.times);
const smooth=x=>{x=Math.max(0,Math.min(1,x));return x*x*(3-2*x);};
let count=0;
for(let i=0;i<lower.times.length;i++){
  const t=lower.times[i],mix=.4*smooth((t-.10)/.17)*smooth((1.35-t)/.27);
  if(!mix)continue;
  const [a,b,c]=tracks.map(k=>new Quaternion().fromArray(k.values,4*i).normalize());
  const ab=a.clone().multiply(b),chest=ab.clone().multiply(c);
  // Transfer part of the lower-back bend into the next joint. Keep the
  // composed rotation at the rib cage, so the arms retain the authored swing.
  const aNew=a.clone().slerp(new Quaternion().slerp(chest,.33),mix);
  const bNew=aNew.clone().invert().multiply(ab);
  for(const [track,old,next] of [[lower,a,aNew],[middle,b,bNew]]){
    const sign=next.dot(old)<0?-1:1;
    next.normalize().toArray().forEach((v,j)=>track.values[4*i+j]=+(sign*v).toFixed(7));
  }
  count++;
}
let result=raw;
for(const tr of [lower,middle]){
  const start=result.indexOf('"name":"'+tr.name+'"');assert.ok(start>=0);
  const values=result.indexOf('"values":[',start)+9,end=result.indexOf(']',values)+1;
  assert.deepEqual(JSON.parse(result.slice(values,end)),JSON.parse(raw).clip.tracks.find(x=>x.name===tr.name).values);
  result=result.slice(0,values)+JSON.stringify(tr.values)+result.slice(end);
}
assert.deepEqual(JSON.parse(result),data);
console.log(count,'keys per track;',sha(result));
if(process.argv.includes('--apply')){assert.equal(sha(result),edited);assert.equal(sha(fs.readFileSync(file)),stock);fs.writeFileSync(file,result);assert.equal(sha(fs.readFileSync(file)),edited);}
