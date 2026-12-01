"""Measure live bind points and export the existing Showdown combat pose library."""

from hashlib import sha256
import json
from pathlib import Path

import numpy as np
import trimesh

import rig2d


ROOT = Path(__file__).resolve().parents[1]
ART = ROOT / 'art' / 'True3d'
# Measured across the fitted clavicles and at the fitted obi on the approved bases.
ANCHORS = {
    'akuro': (.590,.793), 'chihaya': (.571,.751), 'gendo': (.585,.783),
    'haruki': (.586,.779), 'katsuo': (.583,.777), 'mitsue': (.599,.774),
    'natsuko': (.603,.782), 'rensei': (.592,.773), 'sachiko': (.568,.795),
    'sayo': (.590,.764), 'shizue': (.596,.782), 'shogen': (.572,.791),
    'tamotsu': (.582,.780), 'yasurugi': (.586,.784), 'yosai': (.586,.809),
}
WRISTS = {
    'akuro':.499, 'chihaya':.491, 'gendo':.500, 'haruki':.506, 'katsuo':.512,
    'mitsue':.532, 'natsuko':.513, 'rensei':.493, 'sachiko':.493,
    'sayo':.528, 'shizue':.526, 'shogen':.499, 'tamotsu':.516,
    'yasurugi':.502, 'yosai':.490,
}


def band(points, y, size=.012):
    return points[abs(points[:,1]-y) < size]


def center(points, y):
    lo,hi = np.quantile(points[:,[0,2]], [.10,.90], axis=0)
    return np.array([(lo[0]+hi[0])/2,y,(lo[1]+hi[1])/2])


def rig(row):
    key,h=row['id'],row['height_m']
    source=ART / key / (key + '_base.glb')
    assert sha256(source.read_bytes()).hexdigest() == row['glb_sha256']
    points=trimesh.load_scene(source,process=False).to_mesh().vertices/h
    waist,shoulder=ANCHORS[key]
    body=points[abs(points[:,0])<.063]
    shoulder_y=shoulder-.016
    wrist_y=WRISTS[key]
    y_pelvis=waist-.056
    hips=center(band(body,y_pelvis),y_pelvis)
    chest=center(band(body,shoulder-.092),shoulder-.092)
    neck=center(band(body,shoulder+.016),shoulder+.016)
    head=center(band(body,shoulder+.055),shoulder+.055)
    neck[2]=min(neck[2],chest[2]+.024)
    head[2]=np.clip(head[2],neck[2]-.03,neck[2]+.048)
    spine=center(band(body,waist+.007),waist+.007)
    anchors={'pelvis':hips,'spine':spine,'chest':chest,'neck':neck,'head':head}
    fit=json.loads((ART/key/'weapons'/'fit.json').read_bytes())
    for side,sign in [('R',-1),('L',1)]:
        def arm(y,width,min_x=.055):
            ring=band(points,y)
            ring=ring[(sign*ring[:,0]>min_x)&(ring[:,2]>chest[2]-.084)]
            if len(ring)<15:
                ring=band(points,y,.020)
                ring=ring[sign*ring[:,0]>min_x]
            far=np.quantile(sign*ring[:,0],.96)
            return center(ring[sign*ring[:,0]>far-width],y)

        def leg(y):
            ring=band(points,y)
            return center(ring[(sign*ring[:,0]>.018)&(abs(ring[:,0])<.157)],y)

        s=arm(shoulder_y,.071)
        e=arm(shoulder_y*.49+wrist_y*.51,.065)
        w=arm(wrist_y,.057)
        palm=fit.get('reference_palm_m',{}).get(side)
        if palm:
            grip=np.array(palm)/h
            # Put the virtual grip inside the palm so the fingers can close onto it.
            grip[2]-=.006
        else:
            grip=arm(wrist_y-.032,.055)
        if np.linalg.norm(grip-w)<.023:
            grip=w+(w-e)/np.linalg.norm(w-e)*.038
        anchors.update({
            'upperArm'+side:s, 'forearm'+side:e, 'hand'+side:w, 'grip'+side:grip,
            'thigh'+side:leg(y_pelvis-.014), 'shin'+side:leg(.291),
            'foot'+side:leg(.044),
        })
        anchors['toe'+side]=leg(.012)+[0,0,.034]
    return {'height':h,'joints':{k:np.round(v*h,6).tolist() for k,v in anchors.items()}}


def main():
    rows=json.loads((ART/'roster-receipt.json').read_bytes())['fighters']
    payload={'figures':{row['id']:rig(row) for row in rows},'classes':rig2d.CLASS,'poses':rig2d.LIBS}
    out=ROOT/'js'/'showdown-rig.json'
    out.write_text(json.dumps(payload,separators=(',',':'))+'\n',encoding='utf-8')
    print('Exported',len(rows),'body rigs with combat poses')


if __name__=='__main__':
    main()
