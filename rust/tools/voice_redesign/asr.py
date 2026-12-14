"""Independent offline, unconstrained first-listen transcript; not a pronunciation approval."""
import os,sys, json, wave,hashlib
from pathlib import Path
from generate import OUT,take_name
os.environ.update(HF_HUB_OFFLINE='1',TRANSFORMERS_OFFLINE='1',CUDA_VISIBLE_DEVICES='-1',HF_HUB_DISABLE_TELEMETRY='1')
import torch, numpy as np
from scipy.signal import resample_poly
from transformers import WhisperForConditionalGeneration,WhisperProcessor
from difflib import SequenceMatcher
import re
torch.set_num_threads(3); model=WhisperForConditionalGeneration.from_pretrained(OUT/'asr-base-en',local_files_only=True).cpu().eval();p=WhisperProcessor.from_pretrained(OUT/'asr-base-en',local_files_only=True)
for run in sys.argv[1:]:
    folder=OUT/take_name(run); dest=OUT/(run+'-whisper.json');results=json.loads(dest.read_text('utf-8')) if dest.exists() else {}
    for f in sorted(folder.glob('*.wav')):
        sha=hashlib.sha256(f.read_bytes()).hexdigest()
        if results.get(f.name,{}).get('sha256')==sha:continue
        with wave.open(str(f)) as w:
            assert w.getnchannels()==1 and w.getframerate()==24000
            samples=np.frombuffer(w.readframes(w.getnframes()),'<i2').astype('float32')/32768
        text=json.loads(f.with_suffix('.json').read_text('utf-8'))['request']['text']; words=lambda t:re.findall(r"[a-z0-9']+",t.lower().replace('’',"'"));x=p(resample_poly(samples,2,3),sampling_rate=16000,return_tensors='pt',return_attention_mask=True)
        with torch.inference_mode(): ids=model.generate(x.input_features,attention_mask=x.attention_mask,do_sample=False,max_new_tokens=110)
        s=p.batch_decode(ids,skip_special_tokens=True)[0].strip();results[f.name]=dict(sha256=sha,reference=text,unprompted=s,exact=words(s)==words(text),word_similarity=round(SequenceMatcher(None,words(text),words(s)).ratio(),3))
    (OUT/(run+'-whisper.json')).write_text(json.dumps(results,indent=2,ensure_ascii=False),'utf-8');print(run,len(results),flush=True)
    if run=='replacement-01':
        import subprocess
        subprocess.run([sys.executable,'-B',str(Path(__file__).with_name('align.py')),run],check=True)
