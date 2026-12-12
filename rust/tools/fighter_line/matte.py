"""Mask28: deterministic CPU matte for one fighter on a solid neutral plate."""
import cv2
import numpy as np

SIZE=(832,1216)
K=cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(5,5))


def _nearest_values(image, seeds):
    # DIST_LABEL_PIXEL numbers zero sites independently. Map through actual labels.
    _,lab=cv2.distanceTransformWithLabels((~seeds).astype('uint8'),cv2.DIST_L2,5,labelType=cv2.DIST_LABEL_PIXEL)
    lut=np.empty((lab.max()+1,3),np.uint8); lut[lab[seeds]]=image[seeds]
    return lut[lab].astype('float32')


def isolate(rgb):
    """Return straight-alpha uint8 RGBA and JSON-compatible QA; input HxWx3 RGB."""
    if rgb.dtype!=np.uint8 or rgb.shape!=(SIZE[1],SIZE[0],3):
        raise ValueError('expected 832x1216 uint8 RGB')
    h,w=rgb.shape[:2]
    rim=np.concatenate((rgb[:8].reshape(-1,3),rgb[-8:].reshape(-1,3),rgb[:, :8].reshape(-1,3),rgb[:,-8:].reshape(-1,3)))
    bg=np.median(rim,axis=0).astype(np.float32)
    dev=np.abs(rim-bg).max(1); support=float(np.mean(dev<=8))
    if np.ptp(bg)>18 or support<.72: raise ValueError('border does not support a solid neutral backdrop')
    tol=float(np.clip(np.percentile(dev[dev<=8],95)+2,2,9))
    delta=rgb.astype(np.float32)-bg; key=np.abs(delta).max(2)<=tol
    # In the floor zone, permit travel along smooth neutral shade ramps, but
    # stop at the abrupt or chromatic boundary of the actual boots/legs.
    luma=cv2.cvtColor(rgb,cv2.COLOR_RGB2GRAY)
    step=cv2.morphologyEx(luma,cv2.MORPH_GRADIENT,np.ones((3,3),np.uint8))
    ramp=(np.ptp(delta,axis=2)<=9)&(delta.max(2)<=tol)&(step<=13)
    ramp[:int(.65*h)]=False
    _,lab=cv2.connectedComponents((key|ramp).astype(np.uint8),connectivity=8)
    is_floor=np.zeros(lab.max()+1,bool); is_floor[lab[key]]=True; is_floor[0]=False
    rough=(~is_floor[lab]).astype(np.uint8)
    # A cel-style shadow can have a hard outer contour. Look for a broad
    # shared neutral tone beside/between the shoes, only near the baseline.
    # Remove thin connected regions of that tone, never the entire floor row.
    occupied=np.where(rough.sum(1)>=8)[0]
    if len(occupied):
        end=int(occupied[-1])+1; start=max(int(.60*h),end-50)
        if start<end:
            neutral=(np.ptp(delta[start:end],axis=2)<=7)&(delta[start:end].max(2)<-tol)&(rough[start:end]!=0)
            levels=set(); lum=luma[start:end]
            for row,valid in zip(lum,neutral):
                if valid.sum()<w*.23: continue
                hist=np.bincount(row[valid]//4,minlength=64)
                levels.update(np.where(hist>=w*.23)[0].tolist())
            for level in levels:
                tone=(np.abs(lum.astype('int16')-(level*4+2))<=5)&neutral
                n2,lab2,stats2,_=cv2.connectedComponentsWithStats(tone.astype(np.uint8))
                for i,(x,y,sw,sh,area) in enumerate(stats2[1:],1):
                    if y>0 and sw>=28 and sh<=32 and sw>=3*sh:
                        piece=(lab2==i).astype(np.uint8)
                        halo=cv2.dilate(piece,np.ones((3,3),np.uint8)).astype(bool)
                        rough[start:end][(piece!=0)|(halo&neutral&(lum>level*4+7))]=0
    n,components,stats,_=cv2.connectedComponentsWithStats(rough,connectivity=8)
    if n<=1: raise ValueError('no foreground detected')
    main=int(np.argmax(stats[1:,cv2.CC_STAT_AREA])+1)
    silhouette=components==main
    if silhouette.sum()<h*w*.015: raise ValueError('no substantial fighter silhouette')
    # Trimap: solve edge opacity against nearest local foreground and floor
    # colors. Keep opaque interior unmodified; unmix edge RGB for compositing.
    core=cv2.erode(silhouette.astype('uint8'),K).astype(bool)
    outside=~cv2.dilate(silhouette.astype('uint8'),K).astype(bool)
    # Retain narrow line centers when erosion removes their entire local core.
    dist=cv2.distanceTransform(silhouette.astype('uint8'),cv2.DIST_L2,5)
    core|=silhouette&(dist>=1)&(dist==cv2.dilate(dist,K))&(np.abs(delta).max(2)>30)
    if not core.any() or not outside.any(): raise ValueError('unusable silhouette')
    F=_nearest_values(rgb,core); B=_nearest_values(rgb,outside)
    D=F-B; denom=(D*D).sum(2); obs=rgb.astype(np.float32)-B
    alpha=np.where(denom>9,(obs*D).sum(2)/np.maximum(1,denom),silhouette).clip(0,1)
    alpha[core]=1; alpha[outside]=0
    a=np.rint(255*alpha).astype(np.uint8)
    out=np.empty((h,w,4),np.uint8); out[:,:,:3]=np.rint((B+obs/np.maximum(alpha[:,:,None],1/255)).clip(0,255)).astype(np.uint8); out[a==0,:3]=0; out[:,:,3]=a
    ys,xs=np.where(a>=128)
    left,right,top,bottom=map(int,(xs.min(),xs.max(),ys.min(),ys.max()))
    margins=dict(left=left,right=w-right-1,top=top,bottom=h-bottom-1)
    flags=[]
    if margins['bottom']==0: flags.append('feet_at_frame')
    elif margins['bottom']<8: flags.append('feet_near_frame')
    if min(margins[k] for k in ('top','left','right'))<3: flags.append('other_edge_at_risk')
    if bottom-top+1<h*.52: flags.append('short_silhouette')
    if np.any(np.delete(stats[1:,cv2.CC_STAT_AREA],main-1)>150): flags.append('detached_regions')
    return out,{'accepted':not flags,'flags':flags,'margins_px':margins,'bbox_xyxy_inclusive':[left,top,right,bottom],
                'background_rgb':bg.astype(int).tolist(),'border_support':round(support,4)}


def main(argv=None):
    import argparse
    import json
    import sys
    from pathlib import Path
    from PIL import Image
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('input',type=Path)
    parser.add_argument('output',type=Path,help='new RGBA PNG under the Mask28 tool directory')
    parser.add_argument('--write-review',action='store_true',help='also save flagged candidates, still exit 2')
    args=parser.parse_args(argv)
    try:
        dst=args.output.resolve()
        if not dst.is_relative_to(Path(__file__).resolve().parent) or dst.suffix.lower()!='.png':
            raise ValueError('output must be a PNG under Mask28')
        if dst.exists(): raise ValueError(f'will not overwrite: {dst}')
        with Image.open(args.input) as im:
            if im.size!=SIZE: raise ValueError('expected 832x1216; input is never resized')
            if 'A' in im.getbands() or 'transparency' in im.info:
                if im.convert('RGBA').getchannel('A').getextrema()!=(255,255): raise ValueError('input must be opaque')
            rgba,qa=isolate(np.asarray(im.convert('RGB')))
        qa['output']=None
        if qa['accepted'] or args.write_review:
            dst.parent.mkdir(parents=True,exist_ok=True)
            with dst.open('xb') as stream:
                try: Image.fromarray(rgba).save(stream,format='PNG')
                except Exception:
                    stream.close(); dst.unlink(missing_ok=True); raise
            qa['output']=str(dst)
        print(json.dumps(qa)); return 0 if qa['accepted'] else 2
    except (OSError,ValueError,cv2.error) as exc:
        print(json.dumps({'accepted':False,'error':str(exc)}),file=sys.stderr); return 1


if __name__=='__main__': raise SystemExit(main())
