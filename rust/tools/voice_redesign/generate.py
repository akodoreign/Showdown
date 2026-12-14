"""Original text-conditioned English auditions. No reference audio input or live-output option."""
from pathlib import Path
import argparse, hashlib, json, os, re, time, wave
HERE=Path(__file__).resolve().parent
OUT=Path.home()/'Documents/Showdown-Voice-Redesign'
SNAP='5ecdb67327fd37bb2e042aab12ff7391903235d3'
MODEL='Qwen3-TTS-12Hz-1.7B-VoiceDesign'
def take_name(s):
    if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._-]*',s): raise ValueError(s)
    return s

def main():
    p=argparse.ArgumentParser();p.add_argument('--queue',type=Path,default=HERE/'audition.json');p.add_argument('--run',default='casting-01');args=p.parse_args()
    folder=OUT/take_name(args.run);folder.mkdir(parents=True,exist_ok=True)
    os.environ.update(HF_HUB_OFFLINE='1',TRANSFORMERS_OFFLINE='1',CUDA_VISIBLE_DEVICES='-1',OMP_NUM_THREADS='6',MKL_NUM_THREADS='6',NUMBA_CACHE_DIR=str(OUT/'numba'),TMP=str(OUT),TEMP=str(OUT),HF_HUB_DISABLE_TELEMETRY='1')
    import numpy as np, torch
    from qwen_tts import Qwen3TTSModel
    torch.set_num_threads(6);torch.set_num_interop_threads(1)
    cast=json.loads((HERE/'cast.json').read_text('utf-8'));queue=json.loads(args.queue.read_text('utf-8'))
    model=Qwen3TTSModel.from_pretrained(str(Path.home()/'.cache/huggingface/hub'/('models--Qwen--'+MODEL)/'snapshots'/SNAP),device_map='cpu',dtype=torch.float32,attn_implementation='sdpa',local_files_only=True)
    assert model.model.device.type=='cpu'
    for row in queue:
        key=take_name(row['cue']+'-'+row['take']); path=folder/(key+'.wav'); receipt=path.with_suffix('.json')
        voice=row.get('voice') or cast[row['speaker']]['voice'];seed=row.get('seed',cast.get(row['speaker'],{}).get('seed'));spoken=row.get('spoken',row['text']); prompt='Natural English, one original voice, dry close microphone. '+voice+' '+row['direction'];req=dict(row,seed=seed,prompt=prompt,spoken=spoken,model=MODEL,snapshot=SNAP)
        if receipt.exists():
            old=json.loads(receipt.read_text('utf-8'));assert old['request']==req and hashlib.sha256(path.read_bytes()).hexdigest()==old['sha256'], 'use fresh run name';continue
        if path.exists(): raise FileExistsError(path)
        torch.manual_seed(seed);start=time.monotonic();print('Generate',key,flush=True)
        with torch.inference_mode():
            (a,),sr=model.generate_voice_design(text=spoken,instruct=prompt,language='English',max_new_tokens=max(72,18+len(spoken.split())*11))
        a=np.asarray(a,dtype=np.float32);assert sr==24000 and a.ndim==1 and np.isfinite(a).all() and np.abs(a).max()>.01
        gain=min(0.82/np.abs(a).max(),0.10/max(1e-5,np.sqrt(np.mean(a*a))))
        b=np.rint(a*gain*32767).astype('<i2');assert np.abs(b.astype('int32')).max()<32767
        with wave.open(str(path),'wb') as f: f.setparams((1,2,sr,0,'NONE','not compressed'));f.writeframes(b.tobytes())
        rec=dict(request=req,file=path.name,sha256=hashlib.sha256(path.read_bytes()).hexdigest(),samples=len(b),hz=sr,raw_peak=float(np.abs(a).max()),gain=float(gain),seconds=len(b)/sr,generation_s=round(time.monotonic()-start,2),device='cpu')
        receipt.write_text(json.dumps(rec,ensure_ascii=False,indent=2),encoding='utf-8');print('Saved',path.name,rec['seconds'],rec['generation_s'],flush=True)
if __name__=='__main__':main()
