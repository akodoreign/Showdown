"""Painted-world animation. All fields are periodic; no video input or inference."""
import math
import cv2 as cv
import numpy as np

W,H=1280,704
X,Y=np.meshgrid(np.arange(W,dtype='f'),np.arange(H,dtype='f'))
x,y=X[::4,::4]/W,Y[::4,::4]/H
pi=math.pi
sin,cos=np.sin,np.cos

def bell(u,w): return np.exp(-(u/w)**2)
def sat(z): return np.clip(z,0,1)
def full(field): return cv.resize(np.asarray(field,dtype=np.float32),(W,H),interpolation=cv.INTER_CUBIC)
def warp(im,dx,dy):
    return cv.remap(im,X+full(dx),Y+full(dy),cv.INTER_LINEAR,borderMode=cv.BORDER_REFLECT_101)
def shine(im,field,bgr):
    a=full(field)
    return cv.merge([cv.add(c,a*gain,dtype=cv.CV_8U) for c,gain in zip(cv.split(im),bgr)])

def make(root,shot):
    name=shot['name'].removeprefix('est_')
    im=cv.imread(str(root/shot['image']))
    assert im.shape==(H,W,3)
    b,g,r=cv.split(cv.resize(im,(320,176),interpolation=cv.INTER_AREA).astype('f'))
    lum=(2*g+r+b)/4
    rng=np.random.default_rng(shot['seed'])
    cloud=cv.resize(rng.normal(size=(8,16)).astype('f'),(320,176),interpolation=cv.INTER_CUBIC)
    drops=rng.random((590,4)); zero=x*0
    warm=sat((r-b-6)/60)*sat((r-32)/96)
    heat=cv.GaussianBlur(warm,(0,0),5)
    pools={ # source light anchors, radii and relative falloff
        'iuchiban_tomb':(.465,.73,.092,.27),'kaiu_sake_cellar':(.77,.62,.32,.35),
        'phoenix_shrine':(.49,.81,.4,.19),'ryoko_teahouse':(.47,.68,.5,.19),
        'tournament_arena':(.49,.79,.36,.17),'arena_steps':(.5,.64,.26,.28),
        'arena_gate':(.5,.50,.26,.31),'arena_under_stands':(.8,.74,.27,.19),
        'tournament_guest_room':(.57,.34,.44,.44),'tournament_lodging_door':(.23,.5,.33,.47),
        'mask_cellar':(.44,.47,.6,.3),'khadi_ritual_chamber':(.5,.41,.23,.41),
        'tamoris_furnace':(.51,.59,.16,.13)}
    if name in pools:
        u,v,w,h=pools[name]; halo=bell(x-u,w)*bell(y-v,h)
    windows=zero.copy()
    for u,v,w,h in [(51,109,35,40),(146,102,18,21),(203,107,11,13),(296,107,11,13),(355,102,18,21),(448,109,35,40)]:
        windows+=sat((1-((500*x-u)/w)**2-((275*y-v)/h)**2)*7)
    def frame(t):
        a=2*pi*t; e=.5-.5*cos(a); gust=sin(13*x-a+2*y)+.36*sin(27*x-2*a+6*y)
        if name=='menu_thunder_veil':
            pulse=sum(h*math.exp(-((t-c)/w)**2) for c,w,h in [(.238,.08,.45),(.321,.025,1),(.375,.045,.44),(.7,.125,.32)])
            sky=sat((.225-y)*55); floor=sat((y-.561)*16)
            wave=sin(200*y+7*x-5*a+2*sin(14*x+a))
            s=warp(im,floor*wave*.86*sat(b/90),floor*.38*sin(295*y-3*a))
            f=sky*(.4+sat((b-70)/80))*(pulse-.24+.11*gust)+floor*bell(x-.53,.24)*sat(b/105)*(.85*pulse+.21*wave)
            s=shine(s,f,(54,38,48)); l=np.zeros((H,W),'uint8')
            for u,v,z,k in drops:
                j=int(((v+t*(3+int(z*5)))%1)*760)-35;i=int((u*1500-j*.235)%1500)-42
                cv.line(l,(i,j),(i-int(2+z*5),j+int(8+z*18)),int(9+z*z*48),1,cv.LINE_AA)
                p=(k+3*t)%1
                if z>.72 and p<.58:
                    cv.ellipse(l,(int(u*W),int(417+v*287)),(int(2+34*p),int(1+8*p)),0,0,360,int(56*(1-p/.58)),1,cv.LINE_AA)
            return cv.add(s,cv.merge([l,l,l]))
        if name.startswith('steppe_'):
            if name=='steppe_grass':
                wind=gust*sat((1-y)*2.8)*sat((y-.23)*16)
                return shine(warp(im,wind*12,wind*2.2),wind*sat(lum/150),(3,9,13))
            sky=sat((.5-y)*9); s=warp(im,sky*(9*sin(a)+2*gust),sky*1.6*cos(a))
            if name=='steppe_hawk':
                # Hand-drawn primaries and forked tail. Bank at each turn of the ellipse.
                u,v=655+412*cos(a),229+86*sin(a); scale=1.12+.43*sin(a)
                path=[]
                for side in [-1,1]:
                    wing=[(0,-9),(3,-6),(7,-4),(19,-9),(30,-8),(42,-13),(36,-7),(44,-9),(37,-4),(43,-5),(33,0),(22,2),(11,2),(4,5),(6,13),(0,11)]
                    for i,j in (wing if side<0 else wing[::-1]):
                        path.append((side*i*(.86+.14*sin(3*a)),j+abs(i)*.1*cos(3*a)))
                angle=math.atan2(86*cos(a),-412*sin(a))+pi/2
                mat=np.array([[cos(angle),sin(angle)],[-sin(angle),cos(angle)]])
                cv.fillPoly(s,[np.rint((np.array(path)@mat*scale+[u,v])*16).astype('i')],(36,25,41),cv.LINE_AA,4)
            else:
                for n,(i,j,z) in enumerate([(179,370,1),(452,420,.65),(611,425,.6),(843,409,.7),(1008,393,.74),(1228,399,.55)]):
                    p=[]
                    for d in [0,1]:
                        for k in (range(31) if not d else range(30,-1,-1)):
                            h=k/30; p.append((int(i+z*k*2.7),int(j+5+z*(d*(22-6*h)+h*(9*sin(h*7-2*a+n)+5*sin(a+n))))))
                    cv.fillPoly(s,[np.array(p,'i')],[(88,44,90),(52,49,143)][n%2],cv.LINE_AA)
                    cv.polylines(s,[np.array(p[:31],'i')],False,(101,155,216),1,cv.LINE_AA)
            return s
        if name in pools:
            # Diffuse bounce and source radiance have different temporal responses.
            q=.67*sin(a-.8)+.23*sin(3*a+.6)+.10*sin(7*a-1.2)
            if name in ('khadi_ritual_chamber','tamoris_furnace','iuchiban_tomb'):q=-cos(a)
            glint=.09*sin(4*a+9*x+68*y)*sat((y-.55)*8)
            light=halo*(.48*q+.21*sin(a-4*x)+glint)+(.5*heat+.42*warm)*q*(halo if name=='iuchiban_tomb' else .45)
            return shine(im,light,(5,17,37) if name not in ('khadi_ritual_chamber','iuchiban_tomb','tamoris_furnace') else (4,8,42))
        if name=='hall_of_mirrors':
            light=windows*(bell(x-.5+.43*cos(a)+.11*(y-.38),.064)+.25*bell(x-.52+.43*cos(a)+.11*(y-.38),.014))
            return shine(im,light,(41,47,55))
        if name=='ryoko_rooftops':
            veil=bell(y-.278-.017*sin(11*x-a),.079)*(.62+.25*gust+.1*cloud)
            return shine(im,veil+warm*.38*sin(3*a+11*x)*sat((y-.37)*16),(35,14,26))
        if name=='kaiu_wall':
            ember=cv.GaussianBlur(sat((r-g-28)/44)*sat((r-94)/64),(0,0),2.2)
            return shine(im,(ember+.12*heat)*(sin(5*a+13*x)+.52*sin(9*a+20*x)+.6*sin(a)),(10,36,58))
        if name in ('fishing_dock','fishing_village','lion_province'):
            water=sat((b-r+2)/29)*sat((g-r+8)/24)*sat((y-.22)*16) if name!='lion_province' else sat((y-.69)*26)*sat((r-90)/80)
            ripple=sin(163*y+7*x+2*sin(28*x+a)-3*a+cloud)+.55*sin(276*y+14*x-2*a)
            return shine(warp(im,water*ripple*1.25,water*ripple*.94),water*sat((ripple-.68)*1.8)**2,(29,35,39))
        if name=='lion_war_tent':
            field=zero.copy()
            for u,v,w,h in [(370,221,4,14),(225,218,6,9),(398,70,3,10),(22,98,3,9),(104,93,2,8)]:
                field+=bell(500*x-u,w)*bell(275*y-v,h)*sin(a*2+v+y*36)
            return warp(im,field*4.2,field*1.3)
        if name in ('unicorn_caravan','kakita_dojo','kakita_academy_exterior','togashi_mountain_path'):
            field={'unicorn_caravan':sat((y-.756)*11)*sat((1-y)*8),'kakita_dojo':sat((b-r-6)/22)*sat((lum-85)/61)*sat((y-.12)*8),'kakita_academy_exterior':sat((.44-y)*6)*sat((r-g+6)/34),'togashi_mountain_path':sat((y-.64)*5)*sat((g-r+10)/39)}[name]
            wind=cv.GaussianBlur(field,(0,0),1.5)*gust
            return shine(warp(im,wind*5.7,wind*1.7),wind,(4,7,9))
        if name=='dragon_mountains_dusk':
            return shine(im,bell(y-.27,.19)*(.7*sin(a+3*x)+.3*gust),(14,16,24))
        assert name in ('kaiu_road','kaiu_barracks','magistrate_office','magistrates_court','ryoko_market','road_north')
        shadow=bell(x-1.6*t+.3+.22*(y-.5)+.037*cloud,.245)*e*sat(lum/130)*sat((y-.08)*8)
        return shine(im,shadow,(15,23,32) if name in ('magistrate_office','road_north') else (-18,-30,-35))
    return frame
