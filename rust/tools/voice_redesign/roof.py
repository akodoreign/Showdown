"""Rebuild the Mitsue rooftop audio-only scene on the exact native 60 Hz timeline."""
import wave
from generate import OUT
from review import load,save,clock

def main():
    d=load(OUT/'story-export.json');pages=[p for c in d['chapters'] if c['fighter']=='mitsue' for p in c['pages'] if p['id']=='mitsue.beat2'];total=sum(p['ticks'] for p in pages)*400;pcm=bytearray(total*2);edl=[];vtt=['WEBVTT',''];
    for p in pages:
        start=p['start_tick']*400;maxn=p['ticks']*400;l=p['beat'].get('Line');row=dict(start=start,slot_samples=maxn,beat=p['ordinal'],kind='direction' if not l else 'line');edl.append(row)
        if l:
            cue=f"mitsue.beat2.beat.{p['ordinal']}";src=OUT/'scene-01'/(cue+'-RoofA.wav');receipt=load(src.with_suffix('.json'));assert receipt['request']['text']==l['text'];
            with wave.open(str(src)) as w:n=w.getnframes();assert n<=maxn,(cue,n,maxn);pcm[start*2:(start+n)*2]=w.readframes(n)
            row.update(cue=cue,file=src.relative_to(OUT).as_posix(),end_speech_sample=start+n,text=l['text']);vtt.extend([f'{clock(start)} --> {clock(start+n)}',l['text'],''])
    with wave.open(str(OUT/'MITSUE-ROOFTOP.wav'),'wb') as w:w.setparams((1,2,24000,0,'NONE','not compressed'));w.writeframes(pcm)
    with wave.open(str(OUT/'MITSUE-ROOFTOP.wav'),'rb') as w:assert w.getnframes()==total and w.readframes(total)==pcm
    save(OUT/'MITSUE-ROOFTOP-edl.json',edl);(OUT/'MITSUE-ROOFTOP.vtt').write_text('\n'.join(vtt),'utf-8');print('native scene frames, samples',total//400,total)
if __name__=='__main__':main()
