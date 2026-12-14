"""Build a scored, chaptered viewing copy from the exact decoded shot order."""
from render import ROOT, DEST, SIZES, inventory, sha
import json, subprocess, tempfile, sys
from pathlib import Path


def assemble(groups, output):
    tracks=[]; cuts=[]; frame=0; meta=[';FFMETADATA1']; unique=set()
    for group in groups:
        index=json.loads((DEST/group/'index.json').read_text())
        for row,source in zip(index['shots'],inventory(group),strict=True):
            name=row['name']; assert name==source['name'] and name not in unique
            unique.add(name)
            path=ROOT/row['path'];assert path==DEST/group/(name+'.mp4')
            assert sha(path)==row['sha256'] and row['source_sha256']==source['source_sha256']
            assert row['fps']==24 and row['frames']==source['length']-int(group!='flashbacks')
            tracks.append("file '"+path.as_posix().replace("'", "'\\''")+"'")
            title=name.split('_',1)[1].replace('_',' ').title()
            cuts.append(dict(name=name,start_frame=frame,title=title,group=group))
            meta+=['[CHAPTER]','TIMEBASE=1/24',f'START={frame}',f'END={frame+row["frames"]}','title='+title]
            frame+=row['frames']
    assert len(unique)==sum(SIZES[g] for g in groups)
    with tempfile.TemporaryDirectory(dir=output.parent) as td:
        folder=Path(td);seq=folder/'list.txt';tags=folder/'tags.txt';raw=folder/'video.mp4'
        seq.write_text('\n'.join(tracks)+'\n',encoding='utf8');tags.write_text('\n'.join(meta)+'\n',encoding='utf8')
        ff=['ffmpeg','-v','error','-y','-nostdin']
        subprocess.run(ff+['-f','concat','-safe','0','-i',seq,'-map','0:v:0','-c:v','copy','-video_track_timescale','24000',raw],check=True)
        duration=frame/24
        cmd=ff+['-i',raw,'-stream_loop','-1','-i',ROOT/'assets/music/banners_at_dawn.ogg','-f','ffmetadata','-i',tags]
        mix=f'[1:a]atrim=duration={duration},afade=t=in:d=1,afade=t=out:st={duration-3}:d=3,volume=0.62[music]'
        if 'lore_iron_heartbeat' in unique:
            start=next(c['start_frame'] for c in cuts if c['name']=='lore_iron_heartbeat')
            import heartbeat
            cmd+=['-i',heartbeat.source(ROOT)]
            hit=(start+heartbeat.IMPACT_FRAME)/24
            mix+=f";[music]volume='1-0.8*exp(-((t-{hit})/0.54)^2)':eval=frame[bed]"
            mix+=f';[3:a]aresample=48000,adelay={start*heartbeat.SAMPLES_PER_FRAME}S:all=1[heart];[bed][heart]amix=inputs=2:duration=first:normalize=0,alimiter=limit=0.95:latency=1[out]'
        else:mix=mix.replace('[music]','[out]')
        movie=folder/'movie.mp4'
        subprocess.run(cmd+['-filter_complex',mix,'-map','0:v:0','-map','[out]','-map_chapters','2','-c:v','copy','-c:a','aac','-b:a','192k','-movflags','+faststart',movie],check=True)
        info=json.loads(subprocess.check_output(['ffprobe','-v','error','-count_frames','-show_chapters','-show_streams','-of','json',movie]))
        v,a=info['streams'][:2];assert int(v['nb_read_frames'])==frame and a['codec_type']=='audio'
        assert abs(float(v['duration'])-duration)<.01 and abs(float(a['duration'])-duration)<.05
        assert len(info['chapters'])==len(cuts)
        movie.replace(output)
    output.with_suffix('.json').write_text(json.dumps(dict(shots=cuts,frames=frame,sha256=sha(output)),indent=2)+'\n')
    print(output,len(cuts),frame,duration,output.stat().st_size)

if __name__=='__main__':
    assemble(sys.argv[2:] or ['menu','flashbacks','cards','steppe','locations'],Path(sys.argv[1]).resolve())
