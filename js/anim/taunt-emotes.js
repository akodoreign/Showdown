// Ordered like the installed speech takes and roster quote arrays, not the two win voice files.
// Each number names a different recorded performance in the shipped direction bank. The
// optional folder is an actor-specific, hash-checked native take; never require the pack.
import {MathUtils, Quaternion, QuaternionKeyframeTrack} from 'three';
import {HumanoidPlayback} from './humanoid-playback.js';
import {localMotions, motionAvailable, legacyMotionAvailable, nativeRecord} from './local-motions.js';
// Names are semantic shorthand for the shipped motion-bank IDs. Keep the native
// alternatives explicit: e.g. a pointing line and a hand raised to speak are not aliases.
const take=(id,folder)=>Object.freeze({id,folder});
const agree=take(25),stomp=take(26),heart=take(27),hello=take(28),breath=take(31),inspect=take(34),
  scratch=take(36),bow=take(41,'quick-informal-bow'),courtBow=take(42),listen=take(47),rally=take(49),
  shout=take(51),cheer=take(59),pound=take(88),ready=take(89),wave=take(290),flourish=take(297),
  armsUp=take(298),celebrate=take(303),oneArmUp=take(306),hipTalk=take(309),speakUp=take(310),
  angryTalk=take(311),openHands=take(313),offer=take(314),handOnHip=take(315),shrug=take(317),
  scheme=take(318),fistPump=take(403),jazzHands=take(408),fingerWag=take(409),cutThroat=take(411);
const point=take(310,'pointing-forward'),chest=take(88,'downloads--standing-taunt-chest-thump-365d5fda37'),
  warm=take(385,'arm-stretching'),tease=take(27,'kiss'),scold=take(409,'disappointed'),
  sheathe=take(297,'sheathing-sword'),speakF=take(313,'downloads--humanf-talk01-c52ef25486'),
  speakM=take(314,'downloads--humanm-talk01-0d9add69c8');
const role=(intro,win,roundWin,taunt)=>({intro,win,roundWin,taunt});
//                    intro takes           displayed final quotes            round signature / combat provocation
const cast={
  natsuko:  role([fistPump,point],      [pound,shrug,wave],               oneArmUp,fingerWag),
  rensei:   role([bow,ready],           [agree,flourish,offer],           courtBow,scratch),
  gendo:    role([listen,point],        [speakM,fingerWag,agree],         hipTalk,shrug),
  shizue:   role([speakUp,ready],       [speakF,listen,bow],              agree,flourish),
  haruki:   role([bow,speakUp],         [jazzHands,scratch,openHands],    flourish,listen),
  mitsue:   role([scheme,handOnHip],    [shrug,tease,point],              wave,inspect),
  tamotsu:  role([hello,hipTalk],       [speakM,shrug,rally],             celebrate,wave),
  sayo:     role([speakF,point],        [offer,fingerWag,handOnHip],      shrug,hipTalk),
  yosai:    role([breath,listen],       [shrug,speakM,jazzHands],         fistPump,warm),
  sachiko:  role([shout,rally],         [chest,armsUp,point],             cheer,stomp),
  yasurugi: role([ready],               [listen,sheathe,point],           bow,handOnHip),
  shogen:   role([point,ready],         [agree,fingerWag,cheer],          rally,shout),
  akuro:    role([chest,cutThroat],     [scheme,ready,point],             stomp,angryTalk),
  chihaya:  role([hello,handOnHip],     [scold,point,scheme],             armsUp,heart),
  katsuo:   role([scheme,listen],       [speakM,inspect,bow],             cutThroat,speakUp),
};
export function emoteTake(id,kind,index=0,disarmed=false){
  const c=cast[id];if(!c)return;
  if(kind==='win' || kind==='intro'){
    const take=Number.isInteger(index)?c[kind][index]:undefined;
    return disarmed && take===sheathe?courtBow:take;
  }
  if(kind==='roundWin' || kind==='taunt')return c[kind];
}
// Prepare only this actor's assigned native takes during fighter loading. Read serially to
// bound JSON decode peaks. A slow or absent file never swaps the pose halfway through a line.
const upper=/^(Spine[12]?|Neck|Head|(Left|Right)(Shoulder|Arm|ForeArm|Hand))$/;
export async function loadEmoteTakes(id){
  const clips=new Map(), c=cast[id];if(!c)return clips;
  const entries=await localMotions();
  for(const take of [...c.intro,...c.win,c.roundWin,c.taunt]){
    if(!take.folder)continue;
    const entry=entries.find(e=>e.folder===take.folder && motionAvailable(e,id));if(!entry)continue;
    try{
      const {clip}=await nativeRecord(entry,id);
      const tracks=clip.tracks.filter(t=>t.name.endsWith('.quaternion') && upper.test(t.name.split('.')[0]));
      if(tracks.length)clips.set(take.id,{duration:clip.duration,tracks:tracks.map(t=>
        new QuaternionKeyframeTrack(t.name,t.times,t.values))});
    }catch{ /* Stale/missing retarget: play the paired public take. */ }
  }
  return clips;
}
// The direction decoder normally samples the entire body when selecting a clip. Emotes use
// its fitted rotation keys only; keep the live stance, floor, fingers and equipment mounts.
class EmoteDecoder extends HumanoidPlayback {sample(){}}
export function emotePlayback(visual,view,play){
  const {f,model}=visual,c=cast[f.def.id];if(!c)return play;
  const cache=new Map(),bones=model.getObjectByName('Body_Base').skeleton.bones.filter(b=>upper.test(b.name));
  const saved=bones.map(b=>b.quaternion.clone()), q=new Quaternion();let decoder,applied=false;
  function resolve(take){
    const {id}=take;if(cache.has(id))return cache.get(id);
    let clip=view.emoteTakes?.get(id);
    if(!clip){
      const entry=view.motions.entries.find(e=>e.id===id && legacyMotionAvailable(e,f.def.id));if(!entry)return;
      decoder??=new EmoteDecoder(visual);decoder.select(entry,view.motions.data);
      const times=decoder.keys.map(k=>k.t);
      clip={duration:entry.duration,tracks:decoder.driven.flatMap((bone,i)=>upper.test(bone.name)?
        [new QuaternionKeyframeTrack(bone.name+'.quaternion',times,decoder.keys.flatMap(k=>k.angles[i].toArray()))]:[])};
    }
    const bound={duration:clip.duration,channels:clip.tracks.map(t=>{
      const i=bones.findIndex(b=>b.name===t.name.split('.')[0]);return {i,sampler:t.createInterpolant()};
    }).filter(ch=>ch.i>=0)};
    cache.set(id,bound);return bound;
  }
  return ()=>{
    if(applied){bones.forEach((b,i)=>b.quaternion.copy(saved[i]));applied=false;}
    play();
    const cue=f.emoteCue,combat=f.state==='taunt';
    if(!f.grounded || !(combat || (f.state==='intro' && cue?.kind==='intro') ||
      (f.state==='win' && (cue?.kind==='win' || cue?.kind==='roundWin'))))return;
    const kind=combat?'taunt':cue.kind,age=f.sf-(combat?0:cue.startFrame);
    const take=emoteTake(f.def.id,kind,combat?0:cue.index,f.disarmed);if(take==null || !(age>=0))return;
    const ticks=combat?60:kind==='intro'?96:kind==='roundWin'?100:132;
    let weight=MathUtils.smoothstep(age,0,7);
    if(combat)weight*=1-MathUtils.smoothstep(age,ticks-10,ticks);
    if(kind==='intro'){
      const handoff=f.side===1 && f.game?.replyFrame>0?f.game.replyFrame:f.game?.fightFrame;
      weight*=MathUtils.smoothstep(Number.isFinite(handoff)?handoff-f.game.pf:ticks-age,0,10);
    }
    if(!weight)return;
    const clip=resolve(take);if(!clip)return;
    // Take one expressive phrase out of long speech loops rather than accelerating the
    // entire conversation into a single second. Ease in and hold the result, never wrap.
    const span=Math.min(clip.duration,combat?1.35:ticks/60*1.45);
    const time=(clip.duration-span)*.28+span*Math.min(1,age/ticks);
    bones.forEach((b,i)=>saved[i].copy(b.quaternion));applied=true;
    for(const {i,sampler} of clip.channels){
      const b=bones[i];let mix=weight;
      // A two-palm club is not a free-hand gesture. Keep its mounted arm spacing;
      // the upper trunk and head still deliver the line. Other prop IK runs after this layer.
      if(!f.disarmed && (view.tetsubo || view.gendoGear || view.harukiBo || view.yari || view.tamotsuKit || view.nodachi)){
        if(b.name.startsWith('Right') || (view.tetsubo && b.name.startsWith('Left')))continue;
        if(view.gendoGear && b.name.startsWith('Left'))mix*=.65;
      }
      // The yari is mounted independently of its wrist; don't move its ancestor
      // chain after the shaft solver. The guide hand is free for the line.
      if(!f.disarmed && view.yari && b.name.startsWith('Spine'))continue;
      if(b.name.startsWith('Spine'))mix*=.75;
      // Yosai's deep breath folds the skull under the chest at the middle nod.
      // Ease just its two cervical channels; retain the bow and the speaking handoff.
      if(take===breath && f.def.id==='yosai' && kind==='intro' &&
         (b.name==='Neck' || b.name==='Head')){
        mix*=1-.65*MathUtils.smoothstep(age,31,39)*(1-MathUtils.smoothstep(age,42,54));
      }
      q.fromArray(sampler.evaluate(time));
      // On Akuro's nonfinal stomp the neck and skull swing toward the chest
      // together. Ease only the excess rotation; the shallow beats, shoulders,
      // hands and the separately selected final quote keep the original take.
      if(f.def.id==='akuro' && kind==='roundWin' && take===stomp && (b.name==='Neck'||b.name==='Head')){
        const angle=b.quaternion.angleTo(q),soft=b.name==='Neck'?.36:.48;
        if(angle>soft)mix*=(soft-.24*Math.expm1(-(angle-soft)/.24))/angle;
      }
      b.quaternion.slerp(q,mix);
    }
    visual.root.updateMatrixWorld(true);
  };
}
