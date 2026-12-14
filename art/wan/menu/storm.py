"""Rebuild the Plains menu motion study from the installed painting (CPU only)."""
from pathlib import Path
import cv2 as cv, numpy as np, json, subprocess
from PIL import Image, ImageOps
D=Path(__file__).resolve().parent
src=D.parents[2]/'assets/stages/plains_of_thunder.webp'
name='menu_thunder_veil'
im=ImageOps.fit(Image.open(src).convert('RGB'),(1280,704),method=Image.Resampling.LANCZOS)
im.save(D/(name+'.png'))
shot=dict(name=name,seed=421761,length=121,width=1280,height=704,image='art/wan/menu/'+name+'.png',prompt='Locked camera. A distant violet pulse rolls through the existing painted storm clouds and quietly ebbs in the wet stone reflections. Preserve painterly feudal Japan brushwork. Gate and horizon completely still. Seamless return to dusk.',negative='shortcut, camera movement, geometric distortion, people, text, logos, new structures, strobe, jitter, style drift')
(D/'shots.json').write_text(json.dumps([shot],indent=2)+'\n')
cv.setNumThreads(1)
b=np.asarray(im)[:,:,::-1].astype('float32'); y,x=np.mgrid[:704,:1280].astype('float32'); sky=np.clip((300-y)/130,0,1); floor=np.clip((y-396)/140,0,1); axis=np.exp(-((x-641)/309)**2)
bolt=cv.GaussianBlur(np.maximum(b[:,:,0]-156,0)*sky,(0,0),14)
shine=(sky*axis*18+bolt*1.6+floor*axis*np.clip(b[:,:,0]-40,0,120)*.34)[:,:,None]*np.array([1,.68,.77],'f')
rng=np.random.default_rng(421761); rain=rng.random((370,4))
proc=subprocess.Popen(['ffmpeg','-loglevel','error','-y','-f','rawvideo','-pix_fmt','bgr24','-s','1280x704','-r','24','-i','-','-threads','1','-c:v','libx264','-preset','veryfast','-qp','12','-pix_fmt','yuv420p','-movflags','+faststart',str(D/(name+'.mp4'))],stdin=subprocess.PIPE)
assert proc.stdin is not None
shine *= (1-b/255)
for f in range(120):
 t=f/120; pulse=sum(a*np.exp(-((t-c)/w)**2) for c,w,a in [(.27,.065,.38),(.349,.019,.86),(.4,.064,.36),(.776,.085,.23)])
 v=b+shine*pulse; layer=np.zeros((704,1280),'uint8')
 for u,h,z,k in rain:
  py=int(((h+t*(3+int(z*4)))%1)*764)-30; px=int((u*1440-py*.18)%1440)-20
  cv.line(layer,(px,py),(px-int(1+z*3),py+int(6+z*15)),int(7+z*z*37),1,cv.LINE_AA)
  a=(t*3+k)%1
  if z>.70 and a<.52: cv.ellipse(layer,(int(u*1280),int(512+h*194)),(int(2+23*a),int(1+6*a)),0,8,170,int((.52-a)*69),1,cv.LINE_AA)
 proc.stdin.write(np.clip(v+layer[:,:,None],0,255).astype('uint8').tobytes())
proc.stdin.close(); assert proc.wait()==0
cap=cv.VideoCapture(str(D/(name+'.mp4'))); frames=[]; delta=[]
while True:
 ok,img=cap.read()
 if not ok:break
 if frames: delta.append(cv.absdiff(prev,img).mean())
 else:first=img
 prev=img; frames.append(cv.resize(img,(320,176),interpolation=cv.INTER_AREA))
assert len(frames)==120
print('frames',len(frames),'seam MAE',cv.absdiff(first,prev).mean(),'median',np.median(delta),'max',max(delta))
cv.imwrite(str(D/'review.jpg'),np.vstack([np.hstack([frames[i] for i in row]) for row in [[0,32,42],[48,93,119]]]))
