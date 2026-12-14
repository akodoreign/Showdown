"""Make timing-safe audition alternates only. No time stretching, no speech trimming, no live writes."""
from pathlib import Path
import subprocess,wave,hashlib,json
from generate import OUT
from inventory import ogg_meta
from review import load,save

def main():
    q=load(OUT/'take-QA.json');cs={c['cue']:c for c in load(OUT/'cues.json')};rows=[];dest=OUT/'timing-check';dest.mkdir(exist_ok=True)
    for r in q:
        c=cs[r['cue']];p=OUT/r['file'];m=r['metrics'];base=dest/p.parent.name/p.stem;base.mkdir(parents=True,exist_ok=True)
        if not r['asr'].get('exact') or m['true_peak_dbtp']>-1:continue
        with wave.open(str(p)) as w:n=w.getnframes();b=w.readframes(n)
        windows=sorted({u['ticks'] for u in c.get('uses',[])})
        for tick in windows:
            lim=tick*400
            if n>lim:continue
            out=base/f'{tick}ticks.wav'
            with wave.open(str(out),'wb') as w:w.setparams((1,2,24000,0,'NONE','not compressed'));w.writeframes(b+bytes((lim-n)*2))
            with wave.open(str(out),'rb') as w: assert w.getnframes()==lim and w.readframes(n)==b
            rows.append(dict(source=r['file'],file=out.relative_to(OUT).as_posix(),cue=c['cue'],samples=lim,source_samples=n,eligible_uses=[u for u in c['uses'] if u['ticks']==tick]))
        if 'asset_id' in c and m['seconds']<=c['original_seconds']:
            out=base/c['asset_id'];out.parent.mkdir(parents=True,exist_ok=True);sr=c['original_hz'];target=c['original_samples']
            cmd=['ffmpeg','-nostdin','-hide_banner','-loglevel','error','-y','-i',str(p),'-af',f'aresample={sr},apad=whole_len={target},atrim=end_sample={target}','-c:a','libvorbis','-q:a','6',str(out)];subprocess.run(cmd,check=True);z=ogg_meta(out);assert (z['original_hz'],z['original_samples'])==(sr,target)
            subprocess.run(['ffmpeg','-nostdin','-v','error','-i',str(out),'-f','null','-'],check=True)
            rows.append(dict(source=r['file'],file=out.relative_to(OUT).as_posix(),cue=c['cue'],samples=target,hz=sr,encoded_sha256=z['original_sha256']))
    save(OUT/'timing-fits.json',rows);print('fixed-window outputs',len(rows))
if __name__=='__main__':main()
