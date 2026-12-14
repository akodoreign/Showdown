"""Unprompted CPU word alignment on dry audition WAVs, approximate, not phonemes."""
import sys,os,json,wave,hashlib
from generate import OUT,take_name
os.environ.update(CUDA_VISIBLE_DEVICES='-1',HF_HUB_OFFLINE='1',TRANSFORMERS_OFFLINE='1')
import torch,numpy as np
from transformers import pipeline
from scipy.signal import resample_poly
torch.set_num_threads(2)
pipe=pipeline('automatic-speech-recognition',model=str(OUT/'asr-base-en'),device=-1,model_kwargs={'attn_implementation':'eager'})
for run in sys.argv[1:]:
    path=OUT/(run+'-word-alignment.json');m=json.loads(path.read_text('utf-8')) if path.exists() else {}
    for p in sorted((OUT/take_name(run)).glob('*.wav')):
        sha=hashlib.sha256(p.read_bytes()).hexdigest()
        if m.get(p.name,{}).get('sha256')==sha:continue
        with wave.open(str(p)) as f: n=f.getnframes(); assert f.getframerate()==24000;x=np.frombuffer(f.readframes(n),'<i2').astype('float32')/32768
        r=pipe(resample_poly(x,2,3),return_timestamps='word');m[p.name]=dict(r,sha256=sha)
    (OUT/(run+'-word-alignment.json')).write_text(json.dumps(m,ensure_ascii=False,indent=2),'utf-8');print(run,len(m))
