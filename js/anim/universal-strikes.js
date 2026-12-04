// Grounded directional normals. All beat markers follow the actual move clock,
// including weapon speed; no root travel, hitbox steering or local FBX dependency.
import {smooth, set} from './pose-math.js';
export function strikeBeats(m,frame){
  if(!m?.normal || (m.name!=='trackingStrike' && m.name!=='risingMid'))return null;
  const rising=m.name==='risingMid', first=m.startup+1, last=m.startup+m.active;
  const coil=Math.max(1,Math.round(m.startup*(rising?.40:.48)));
  const u=smooth((frame-coil)/(first-coil)),v=smooth((frame-first)/Math.max(1,last-first));
  const weight=smooth(frame/coil)*(1-smooth((frame-last)/Math.max(1,m.total-1-last)));
  return {rising,u,v,weight};
}
// Model-space heading (the model already holds its arena yaw). The staff and
// club fitters use their own existing sockets and grip widths on this arc.
export function shaftAngles({rising,u,v}){
  return rising?[.18+.35*u+.14*v,-.39+.87*u+.15*v]:[-.66+1.24*u+.76*v,.06+.035*u-.07*v];
}
export function directionalBody(home,m,frame,weapon){
  const beat=strikeBeats(m,frame);if(!beat)return null;
  const {rising,u,v,weight}=beat,kick=!rising && weapon==='fists';
  const shape=rising?{
    hy:-.39+.31*u+.035*v,hx:-.025+.14*u,lean:16-19*u,twist:20-39*u-5*v,
    wh:[.26+.29*u,.83+.58*u+.09*v,-.25+.21*u],oh:[.25,1.30+.10*u,.25],
    fl:[.24,.05,.03],fr:[-.23,.05,-.03],head:[-5,2]
  }:kick?{
    hy:-.19+.11*u,hx:.01+.075*u,lean:-7-9*u,tilt:-5-7*u,twist:-25+59*u+15*v,
    wh:[.18,1.32,-.30],oh:[.29-.20*u,1.37,.30+.10*u],fl:[-.06,.05,.04],
    fr:[.20+.83*u-.07*v,.52+.43*u,-.28+.57*u+.29*v],head:[1,-4]
  }:{
    hy:-.17+.075*u,hx:-.04+.16*u,lean:5+6*u,twist:30-52*u-17*v,
    wh:[.13+.43*u,1.05+.10*u,-.35+.42*u+.15*v],oh:[.28-.07*u,1.28,.24],
    fl:[.25,.05,.04],fr:[-.24,.05,-.04],head:[-3,2]
  };
  if(rising && weapon==='fists'){
    shape.wh=[.24+.47*u,.83+.60*u+.08*v,-.24+.32*u];
    shape.oh=[.20,1.30+.08*u,.25];
  }
  if(weapon==='tetsubo'){
    const [yaw,pitch]=shaftAngles(beat),dx=Math.sin(yaw)*Math.cos(pitch),dy=Math.sin(pitch),dz=Math.cos(yaw)*Math.cos(pitch);
    const center=[.32+.09*u,rising?.83+.49*u+.08*v:1.13,-.03];
    const hand=t=>[(center[0]+t*dz)/.86,center[1]+t*dy,center[2]+t*dx];
    shape.wh=hand(.105);shape.oh=hand(-.105);
  }
  // Bank foot tuples may omit the optional depth channel. Initialize it
  // before interpolating the turning leg, rather than adding to undefined.
  home.fl[2]??=0;home.fr[2]??=0;
  return set(home,shape,weight);
}
