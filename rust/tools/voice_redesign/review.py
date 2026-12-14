"""Generate audition/QA/coverage from actual takes; refuse stale receipts. No live writes."""
from generate import OUT,HERE
import json,hashlib,subprocess,wave,math,collections,html
from pathlib import Path
import numpy as np
from scipy.signal import find_peaks

def load(p):return json.loads(p.read_text('utf-8'))
def save(p,x):p.write_text(json.dumps(x,indent=2,ensure_ascii=False),'utf-8')
def loud(p):
    cp=subprocess.run(['ffmpeg','-nostdin','-hide_banner','-i',str(p),'-af','loudnorm=print_format=json','-f','null','-'],capture_output=True,check=True);s=cp.stderr.decode('utf-8',errors='replace');a=s.index('{',s.index('[Parsed_loudnorm'));return json.loads(s[a:s.index('}',a)+1])
def f0(x):
    pitches=[]
    for i in range(0,len(x)-960,240):
        a=x[i:i+960:2];a=a-a.mean();power=a@a
        if power<.09:continue
        r=np.correlate(a,a,'full')[len(a)-1:]/power;ix=find_peaks(r[25:180],height=.53)[0]+25
        if len(ix):pitches.append(12000/ix[0])
    return [round(float(v),1) for v in np.percentile(pitches,[10,50,90])] if pitches else None

def clock(n):
    ms=round(n/24);return f'{ms//3600000:02}:{ms//60000%60:02}:{ms//1000%60:02}.{ms%1000:03}'

def main():
    cues={r['cue']:r for r in load(OUT/'cues.json')};report=[];m={};sr=24000
    for folder in [OUT/s for s in ('casting-01','pickup-01','ensemble-01','scene-01','replacement-01') if (OUT/s).is_dir()]:
        asp=OUT/(folder.name+'-whisper.json');asr=load(asp) if asp.exists() else {};alignpath=OUT/(folder.name+'-word-alignment.json');align=load(alignpath) if alignpath.exists() else {}
        for receipt in sorted(folder.glob('*.json')):
            z=load(receipt);r=z['request'];c=cues[r['cue']];assert (r['text'],r['speaker'])==(c['text'],c['speaker']);p=folder/z['file'];assert hashlib.sha256(p.read_bytes()).hexdigest()==z['sha256'];rel=p.relative_to(OUT).as_posix()
            with wave.open(str(p)) as w:
                assert (w.getnchannels(),w.getsampwidth(),w.getframerate(),w.getnframes())==(1,2,sr,z['samples']);raw=w.readframes(w.getnframes());assert len(raw)==2*z['samples']
            x=np.frombuffer(raw,'<i2'); xf=x.astype(float)/32768;clip=int(np.sum((x==32767)|(x==-32768)));lev=loud(p);nz=np.where(abs(xf)>.01)[0];metric=dict(samples=len(x),seconds=len(x)/sr,lufs=lev['input_i'],true_peak_dbtp=float(lev['input_tp']),clipped_samples=clip,activity_ends_sample_exclusive=int(nz[-1]+1),activity_starts_sample=int(nz[0]),pitch_hz_p10_med_p90=f0(xf));assert not clip
            uses=c.get('uses',[]);budgets=[u['ticks']*400 for u in uses];target=min(budgets) if budgets else round(c['original_seconds']*sr) if 'original_seconds' in c else None
            if target is not None:metric.update(shortest_window_samples=target,over_by_samples=max(len(x)-target,0),fits_all_windows=len(x)<=target)
            e=asr.get(p.name,{}); status='needs human audition';flags=[]
            if not e.get('exact'):flags.append('ASR mismatch' if e else 'ASR pending')
            if target is not None and len(x)>target:flags.append('over window: do not use as drop-in')
            if float(lev['input_tp'])>-1 or clip:flags.append('peak')
            rawwords=align.get(p.name,{}).get('chunks',[])
            flags+=['no phoneme/viseme approval'];m.setdefault(r['cue'],[]).append(rel);report.append(dict(file=rel,cue=r['cue'],speaker=r['speaker'],take=r['take'],text=r['text'],direction=r['direction'],metrics=metric,asr=e,approximate_asr_words=rawwords,flags=flags))
    byfile={r['file']:r for r in report}; casting=load(HERE/'audition.json');lead=casting[:10]
    def reel(name,entries):
        pcm=bytearray();cuesheet=[];vtt=['WEBVTT',''];
        for rel in entries:
            r=byfile[rel];pcm.extend(bytes((6000 if cuesheet else 2400)*2));start=len(pcm)//2
            with wave.open(str(OUT/rel)) as w: pcm.extend(w.readframes(w.getnframes()))
            end=len(pcm)//2;cuesheet.append(dict(file=rel,speaker=r['speaker'],cue=r['cue'],take=r['take'],text=r['text'],in_sample=start,out_sample=end));vtt.extend([f'{clock(start)} --> {clock(end)}',r['speaker']+' ['+r['take']+']: '+r['text'],''])
        with wave.open(str(OUT/(name+'.wav')),'wb') as w:w.setparams((1,2,sr,0,'NONE','not compressed'));w.writeframes(pcm)
        with wave.open(str(OUT/(name+'.wav')),'rb') as w:assert w.getnframes()*2==len(pcm) and w.readframes(w.getnframes())==pcm
        save(OUT/(name+'-edl.json'),cuesheet);(OUT/(name+'.vtt')).write_text('\n'.join(vtt),'utf-8')
    for name,queue in [('AUDITION',lead),('CAST-CALLBACKS',casting[10:])]:reel(name,[f"casting-01/{r['cue']}-{r['take']}.wav" for r in queue]);
    ensemble=[r['file'] for r in report if r['file'].startswith('ensemble-01/')];
    if ensemble:reel('ENSEMBLE',ensemble)
    save(OUT/'take-QA.json',report);coverage=[dict(**c,takes=m.get(k,[]),status='intentional silence' if c['kind']=='silent' else 'audition only' if k in m else 'not rendered') for k,c in cues.items()];save(OUT/'coverage.json',coverage)
    h=['<!doctype html><meta charset=utf-8><title>Showdown casting room</title><style>body{max-width:850px;margin:2em auto;background:#18191b;color:#eee;font:17px system-ui}small{color:#ccc}article{padding:1em 0;border-top:1px solid #555}audio{width:100%}a{color:#abd}</style><h1>Showdown · English casting room</h1><p>Audition only. Same P3 exchange in A and B: compare the question and the refusal to take the bait. Sachiko turns from a private decision to a command. Listen for speaker drift across these switches.</p><audio controls src="AUDITION.wav"></audio><p><a href="AUDITION.vtt">Reel transcript</a> · <a href="coverage.json">Coverage and native windows</a> · <a href="take-QA.json">Measurements and recognition</a></p>']
    for r in sorted(report,key=lambda r:next((i for i,x in enumerate(lead) if x['cue']==r['cue'] and x['take']==r['take']),999)):
        esc=html.escape;h.append('<article><b>'+esc(r['speaker']+' · '+r['take']+' — '+r['text'])+'</b><p>'+esc(r['direction'])+'</p><audio preload="none" controls src="'+esc(r['file'])+'"></audio><small>'+esc(r['cue']+' | '+', '.join(r['flags']))+'</small></article>')
    (OUT/'LISTEN.html').write_text(''.join(h),'utf-8');print('takes',len(report),'covered',len(m),'statuses',dict(collections.Counter(c['status'] for c in coverage)))
if __name__=='__main__':main()
