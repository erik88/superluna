"""Generate Tailwind's SPC and General MIDI files in build/ using only this source.

The score is defined in Python. Bar indexes start at zero. Each row has eight
sixteenth-note positions in 2/4. The final arrangement is assembled before
flute_curve(). Instrument synthesis and BRR encoding follow the score.
"""
import numpy as np
import struct
import math
from pathlib import Path
from scipy import signal
from collections import defaultdict
root = Path(__file__).resolve().parent / 'build'
root.mkdir(exist_ok=True)
name='Meadow Trail - Tailwind'
rate=32000
bars=48
N=34560*bars
length=72*bars
rng=np.random.default_rng(7461)
def note(s):
    if type(s)==int: return s
    return (int(s[-1])+1)*12+'C D EF G A B'.index(s[0])+s.count('#')-s.count('b')
def clock(t):return int(round(9*t+.8*(1-abs(t%2-1))))
events=[]
def put(track,inst,b,j,n,d,v=1):
    start=clock(b*8+j)
    events.append((track,inst,start,note(n),min(length-1,clock(b*8+j+d))-start,v))

# Opening, B and reprise
tune=[
'D5 - . F5 - - D5 Bb4',  'G4 - - - . Bb4 D5 -',
'Eb5 - . G5 - - Eb5 C5', 'F5 - - - . . A4 C5',
'D5 - . F5 - - D5 Bb4',  'A4 - C5 - . F#5 - .',
'G5 - - - - . . .',       'F5 - . Eb5 - C5 - .',
'D5 - . F5 - - D5 Bb4',  'B4 - D5 - . G5 - F5',
'Eb5 - . G5 - - Bb5 -',  'A5 - - - . G5 E5 -',
None,                    'C5 - - A4 - . G4 A4',
'Bb4 - - - - . . .',     '. . F4 - Ab4 - Bb4 -',
'G4 - . Bb4 - - C5 -',    'Eb5 - - - - . . .',
'G4 - . Bb4 - - Db5 -',   'E5 - - - - . . .',
# Turn the falling thirds back up, anticipate F, and lean down into E.
'F5 - - D5 - - Bb4 -',   'B4 - - D5 - F5 - -',
# Two short turns a fifth apart. Give the mallets the next two sixteenths.
'E5 - G5 E5 - C5 Bb4 -', 'A4 - C5 A4 . . A4 C5',
'D5 - . F5 - - D5 Bb4',  'G4 - - - . Bb4 D5 -',
'Eb5 - . G5 - - Eb5 C5', 'F5 - - - . . A4 C5',
'D5 - F5 - . G5 - Bb5',  'F5 - D5 - . B4 D5 -',
'Eb5 - C5 - . A4 - C5',  'Bb4 - - - . . . .']
# Begin the cadence with the same phrase and attack as the opening.
tune[12]=tune[0]

# C. Walk down into G7 from the reprise and again halfway through C.
tune.extend([
'G4 - - B4 - - D5 -',   'F5 - - Eb5 - - D5 -',
'F5 - Eb5 - D5 F5 - Eb5', '. . . . . . . .',
'F4 - - A4 - - C5 -',   'Eb5 - - D5 - - C5 -',
'Eb5 - D5 - C5 Eb5 - D5', '. . . . . . . .',
'G4 - - B4 - - D5 -',   'Ab5 - - G5 - - D5 -',
'F5 - Eb5 - D5 F5 - Eb5', '. . . . . . . .',
'C5 - - E5 - - G5 -',   'Bb5 - - A5 - - G5 -',
'A5 - - - Bb5 - - -',   'C6 - - - - . . .',
])
assert len(tune)==bars
def line(track,inst,b,s,v=1):
    a=s.split()
    assert len(a)==8
    for j,k in enumerate(a):
        if k in ['.','-']:continue
        d=1
        while j+d<len(a) and a[j+d]=='-':d+=1
        dur=[0,.86,1.56,2.77,3.55,4.76][d]
        if inst=='mallet':dur=d-.14
        put(track,inst,b,j,k,dur,v*(.87 if d==1 else 1.02 if j in [0,3,5] else .95))
for b,s in enumerate(tune):
    line(0,'whistle',b,s)
for b,s in {
1:'. . D4 . F4 . . .',3:'. . . C5 A4 . . .',
6:'. . . . D5 . Bb4 D5',7:'. . . . . . . A4',
11:'. . Bb4 . Db5 . . .',14:'. . . . F4 Bb4 D5 F5',15:'Ab5 - . . . . . .',
17:'. . . . . G5 F5 Eb5',19:'. . . . . G5 Bb5 G5',
# Let a falling answer turn upward, then leave room for the flute pickup.
20:'. . D5 . . Bb4 . F4',21:'. . G4 . . G4 B4 D5',
22:'. . E4 G4 Bb4 . . .',23:'. . . . F4 G4 . .',
}.items():line(5,'mallet',b,s,{20:1.04,21:1.09,22:1.10,23:1.18}.get(b,.93))
# Reprise. Keep the 2-5-7 accents from B, then turn the figure up
# through the flute's rests. Repeat one step higher with a falling answer.
for b,(part,dynamic) in enumerate([
    ('. . Bb4 . . D5 . F4',1.02),
    ('. . D4 F4 G4 . . .',1.08),
    ('. . C5 . . Eb5 . G4',1.03),
    ('. . . C5 A4 F4 . .',1.10),
    # Shift the accents to fit the new flute rhythm and back off into the pickup.
    ('. Bb4 . . Eb5 . Bb4 .',1.01),
    ('. D5 . . G4 . . F4',1.00),
    # Share the flute attacks. Open to a sixth on the tonic,
    # then leave room for the descending bass pickup.
    ('C5 - G4 - . F4 - A4',1.06),
    ('D4 - - - . . . .',1.05),
],24):
    line(5,'mallet',b,part,dynamic)
# Anticipate the downbeat by one sixteenth and hold through the bar line.
turn_ends={clock(b*8+7) for b in (34,38,42)}
events=[(ch,ins,t,n,38 if ch==0 and t in turn_ends else ln,v)
        for ch,ins,t,n,ln,v in events]
for b,part in {
32:'. . D4 . . F4 . .', 33:'. . B3 . . D4 . .',
35:'. . . G4 C5 - . .',36:'. . C4 . . Eb4 . .',
37:'. . A3 . . C4 . .',39:'. . . F4 Bb4 - F4 D4',
40:'. . D4 . . F4 . .',41:'. . F4 . . B4 . .',
42:'. G4 . Eb4 - . Bb3 .',
45:'. . E4 . . G4 . .',46:'F5 - . . G5 - . .',
47:'A5 - - . . F4 A4 C5',
}.items():
    line(5,'mallet',b,part,{35:.75,39:1.05,42:.86}.get(b,.92))
# Answer in two rising pairs, then settle under the returning flute.
for j,n,d,v in [
    (0,'C4',1.45,1.30),(2,'G4',.78,1.12),(3,'Eb4',1.55,1.34),
    (5,'Bb4',1.32,1.42),(7,'G4',.79,1.08),
]:
    put(5,'mallet',43,j,n,d,v)
put(5,'mallet',44,0,'C5',1.32,1.20)
put(5,'mallet',44,2,'G4',.78,1.04)
put(5,'mallet',44,3,'Bb4',.89,.94)
# Let the mallet speak one 15 ms tick behind the kick on the two downbeats.
events=[(ch,ins,t+1,n,d-1,v*.84) if ch==5 and t in (30*72,31*72)
        else (ch,ins,t,n,d,v) for ch,ins,t,n,d,v in events]
# Carry the flute across the phrase boundary and into the cadence.
# Leave a tick between attacks, with no slide between notes.
for i,(ch,ins,st,n,ln,vol) in enumerate(events):
    if ins=='whistle' and clock(21*8+5)<=st<clock(23*8):
        following=min(e[2] for e in events if e[0]==0 and e[2]>st)
        events[i]=(ch,ins,st,n,following-st-1,vol)
# Give the pickup a connected articulation without any inter-note slides.
for i,(ch,ins,st,n,ln,vol) in enumerate(events):
    if ins=='whistle' and st>=clock(23*8+6) and st<clock(24*8):
        end=clock(23*8+7) if n==note('A4') else clock(24*8)
        events[i]=(ch,ins,st,n,end-st-1,vol)
chords={'B':'D4 F4','B6':'D4 G4','G':'B3 F4','C':'Eb4 G4','F':'A3 Eb4','Cm':'Eb4 Bb4',
 'D':'C4 F#4','g':'Bb3 D4','g7':'Bb3 F4','E':'C4 G4','o':'Db4 G4','o2':'E4 Bb4','c':'E4 Bb4',
 'B7':'D4 Ab4','F9':'Eb4 G4','Eb':'G3 Bb3','F2':'A3 C4','E2':'G4 Bb4','B2':'F4 Bb4'}
chart=[
'Bb2 B F2 B6','G2 g D3 g7','C3 C G2 Cm','F2 F C3 F2',
'Bb2 B F2 B6','D2 D A2 D','G2 g D3 g7','F2 F9 A2 F',
'Bb2 B F2 B6','G2 G B2 G','C3 C G2 Cm','E2 o Bb2 o2',
'F2 B F2 B6','F2 F C3 F2','Bb2 B F2 B2','Bb2 B7 F2 B7',
'Eb2 E Bb2 Eb','Eb2 E2 Bb2 E','E2 o Bb2 o2','E2 o G2 o2',
'F2 B D3 B2','G2 G B2 G','C3 c G2 c','F2 F9 C3 F',
'Bb2 B F2 B6','G2 g D3 g7','C3 C G2 Cm','F2 F C3 F2',
'D2 B Eb2 E2','F2 B G2 G','C3 C F2 F','Bb2 B F2 F2']
chords.update({'Dm':'C4 F4','Dm2':'F4 A4','Fadd':'G3 C4','open':'Bb3 F4'})
chart[23]='F2 F9 C3 F2'
chart[27]='F2 open C3 F2'
chart.extend([
'G2 G D3 G','G2 G B2 G','C3 C G2 Cm','C3 C A2 F2',
'F2 F C3 F2','F2 F A2 F','Bb2 B F2 B6','Bb2 B A2 B7',
'G2 G D3 G','G2 G B2 G','C3 C G2 Cm','C3 C G2 Cm',
'C3 c G2 c','C3 c E2 c','F2 F C3 open','F2 F C3 F2',
])
assert len(chart)==bars
bass_pickups={7:'A2',15:'D3',19:'E2',23:'A2',27:'C3',43:'Bb2'}
for b,row in enumerate(chart):
    a=row.split()
    for j in [0,4]:
        if b in (31,39) and j==4:
            put(1,'bass',b,4,'A2',1.64,.94)
            put(1,'bass',b,6,'Ab2',1.64,.89)
            continue
        put(1,'bass',b,j,a[j//2],2.65 if not j else 1.57 if b in bass_pickups else 2.13,1 if not j else .91)
        if b in (14,23,47) and j==4:continue
        for k,n in enumerate(chords[a[j//2+1]].split()):
            put(2+k,'piano',b,j+2+k*.10,n,1.24 if b%4!=3 else .96,(.91 if j else 1)*[1,.9][k])
    if b in bass_pickups:
        put(1,'bass',b,6,bass_pickups[b],1.48,.76)
    put(6,'kick',b,0,36,1.6,.89)
    if b in (0,8,16,24,32,40):
        put(7,'shaker',b,0,46,1.72,.88)
    if b in (31,39,47):
        put(7,'block',b,2,76,.8,.68)
        continue
    for j in [2,6]:
        if b%4==3 and j==6:continue
        put(7,'shaker',b,j,42,.86,.64 if j==2 else .53)
    if b==23:
        put(6,'rim',b,4,37,1,.54)
    elif b in [7,15]:
        for j,n,v in [(3,62,.68),(4,63,.9),(6,64,.85),(7,64,.59)]:put(6,'bongo',b,j,n,.8,v)
        put(7,'rim',b,4,37,1,.71)
    else:
        put(6,'rim',b,4,37,1.23,.90 if b<16 or b>=24 else .59)
        if b%4==1:
            put(6,'bongo',b,3,63,.82,.6)
            put(6,'bongo',b,6,64,1,.8)
        if b%4==2:put(7,'block',b,7,77,.75,.56)
        if b in (3,11,19,27):put(7,'block',b,6,76,.8,.67)
# Every flute note has its own attack. Match ornaments to recurring motifs.
def point(bar,j):return clock(bar*8+j)
scoops={}
def ornament(bars,j,depth,span):
    for b in bars:
        assert tune[b].split()[j] not in ('-','.')
        scoops[point(b,j)]=(depth,span)
def motif(opening):
    return [b for b,s in enumerate(tune) if s.startswith(opening)]
ornament(motif('D5 - . F5 - -'),3,-1.2,5)
ornament(motif('Eb5 - . G5 - -'),3,-.74,4)
ornament(motif('F5 - - - . . A4 C5'),0,-.8,4)
ornament([9],5,-1.65,5)
ornament([33,37,45],0,-1.25,5)
ornament([41],0,-2.35,7)
ornament([47],0,-.72,4)
ornament([17,19,20,22],0,-1.4,6)
assert set(scoops)<={e[2] for e in events if e[0]==0}
# Insert one extra pass of the opening accompaniment. Use a higher
# flute answer on the second pass.
first=4*72
repeat=[(ch,ins,t+first,n,d,v) for ch,ins,t,n,d,v in events if t<first and ch in (1,2,3,6,7) and not (ch==7 and n==46)]
events=[(ch,ins,t+(first if t>=first else 0),n,d,v) for ch,ins,t,n,d,v in events]+repeat
scoops={t+(first if t>=first else 0):a for t,a in scoops.items()}
for b,part in enumerate([tune[0],'Bb4 - D5 - . G5 - F5',tune[10],'A5 - - - . G5 Eb5 -'],4):
    line(0,'whistle',b,part)
line(5,'mallet',7,'. . F4 . C5 . . .',.93)
for b,j,depth,span in [(4,3,-1.2,5),(5,5,-1.65,5),(6,3,-.74,4)]:
    scoops[point(b,j)]=(depth,span)
# First statement, higher variation, then a literal repeat on all channels.
third=2*first
events=[ev for ev in events if not third<=ev[2]<third+first]
events+=[(ch,ins,t+third,n,d,v) for ch,ins,t,n,d,v in events if t<first]
scoops={t:shape for t,shape in scoops.items() if not third<=t<third+first}
scoops.update({t+third:shape for t,shape in scoops.items() if t<first})
# Omit the secondary-dominant detour and go directly to the cadence.
lo,hi=12*72,16*72
events=[(ch,ins,t-(hi-lo if t>=hi else 0),n,d,v)
        for ch,ins,t,n,d,v in events if not lo<=t<hi]
scoops={t-(hi-lo if t>=hi else 0):a for t,a in scoops.items() if not lo<=t<hi}
# Four bars, two beats per bar. Use the existing rhythm section, with a
# major VI and a one-beat Bb7 pickup into Eb. Leave the B section at bar 16.
events=[e for e in events if not (12*72<=e[2]<16*72 and e[0] in (1,2,3,5))]
beats=[
 ('Bb2','D4','F4'),('F2','D4','Bb4'),
 ('G2','B3','D4'),('D3','G3','B3'),
 ('C3','Eb4','G4'),('F2','A3','C4'),
 ('Bb2','D4','F4'),('F2','D4','Ab4')]
for i,(bass,lower,upper) in enumerate(beats):
    b,j=12+i//2,4*(i%2)
    put(1,'bass',b,j,bass,2.65 if not j else 1.57 if i==7 else 2.13,1 if not j else .91)
    for k,n in enumerate([lower,upper]):
        put(2+k,'piano',b,j+2+k*.10,n,.96 if b==15 else 1.24,(.91 if j else 1)*[1,.9][k])
put(1,'bass',15,6,'D3',1.48,.76)
# A single upbeat becomes a rising answer. Slip three short notes
# between the descending flute attacks, then lead into the Bb7 pickup.
line(5,'mallet',12,'. . . . . Bb4 . .',.79)
line(5,'mallet',13,'. . D4 . . G4 . .',.93)
line(5,'mallet',14,'. Eb4 . G4 . F4 . .',.99)
line(5,'mallet',15,'. . F4 . D5 F5 Ab5 -',1.06)
# Voice memo. The opening D and scooped F keep their original articulation.
# The two 3+3+2 figures rise to A, then the short Bb attacks anticipate the bar.
events=[e for e in events if not (e[0]==0 and 12*72<=e[2]<16*72)]
line(0,'whistle',12,'D5 - . F5 - - G5 -')
line(0,'whistle',13,'A5 - - G5 - - D5 -')
line(0,'whistle',14,'Eb5 - C5 - Bb4 - . .')
put(0,'whistle',14,6,'A4',.83,.77)
put(0,'whistle',14,7,'Bb4',5.46,1.00)
scoops[point(13,0)]=(-2.20,7)
scoops[point(14,7)]=(-.54,3)
assert set(scoops)<={e[2] for e in events if e[0]==0}
def flute_curve(st,ln):
    offset=np.zeros(ln)
    if st in scoops:
        depth,span=scoops[st]
        offset[:span]=depth*(1-np.arange(span)/span)**1.75
    j=np.arange(ln)
    vib=.082*np.sin(2*np.pi*(j-10)/12)*np.clip((j-10)/6,0,1)
    curve=offset+vib
    assert np.max(abs(curve[6:]),initial=0)<.083
    return curve
midi_bends={}
# Make a compact BRR sample bank.
def brr(y,loop):
    # fit each block to the S-DSP's four predictors
    pcm=np.rint(y/max(abs(y))*13500).astype(int).tolist()
    a=b=0
    data=bytearray()
    for pos in range(0,len(pcm),16):
        block=pcm[pos:pos+16]
        best=1e24
        for f in range(4 if pos else 1):
            for shift in range(12,0,-1):
                u,w=a,b
                step=1<<(shift-1)
                err=0
                nibbles=[]
                clip=False
                for target in block:
                    if f==0:p=0
                    elif f==1:p=u+((-u)>>4)
                    elif f==2:p=2*u+((-3*u)>>5)-w+(w>>4)
                    else:p=2*u+((-13*u)>>6)-w+((3*w)>>4)
                    q=(target-p+(step>>1))//step
                    if q>7 or q< -8:
                        clip=True
                        q=min(7,max(-8,q))
                    nibbles.append(q&15)
                    u,w=p+step*q,u
                    err+=(target-u)**2 if abs(u)<16384 else 1e15
                if err<best:
                    best=err
                    result=(u,w,shift,f,nibbles)
                if clip:break
        a,b,shift,f,ns=result
        end=(3 if loop is not None else 1) if pos==len(pcm)-16 else 0
        data.append((shift<<4)|(f<<2)|end)
        data.extend((i<<4)|j for i,j in zip(ns[::2],ns[1::2]))
    return data
bank={}
def sample(inst,hz,length,loop,formula):
    t=np.arange(length)/16000
    y=formula(t,2*np.pi*t*hz)
    if loop is None:y[-160:]*=np.linspace(1,0,160)
    bank[inst]=(hz,brr(y,loop),loop)
def noise(t,lo,hi):
    y=signal.sosfilt(signal.butter(2,[lo,hi],fs=16000,btype='band',output='sos'),rng.normal(size=len(t)))
    return y/np.std(y)
s=np.sin
ex=np.exp
def flute(t,p):
    q=p-.98*(1-ex(-t*82))+.29*ex(-t*44)*s(2*p)
    body=s(q)+.32*s(2*q-.66)+.22*s(3*q+.56)+.082*s(4*q-1.6)+.06*s(5*q+1.3)+.027*s(7*q)
    return (body*(1+.29*ex(-t*23))+.16*noise(t,1200,4200)*ex(-t*47))*(1-ex(-540*t))
def bass(t,p):
    q=p+1.45*(1-ex(-t*95))
    return np.tanh((s(q)+.48*s(2*q+.31)+.26*s(3*q+.61)+.14*s(4*q-.1)+.09*s(5*q))*(1.15+.56*ex(-t*29))+.45*s(7*q)*ex(-t*37)+.15*noise(t,680,3200)*ex(-t*100))*(.36+.64*ex(-t*10))*(1-ex(-540*t))
def keys(t,p):
    y=.105*ex(-110*t)*noise(t,1090,4400)
    for k,v in enumerate([1,.57,.41,.19,.25,.12,.064,.09,.04,.05,.03],1):
        ph=k*p+.61*k*k
        y+=v*(.65*s(ph)+.35*s(ph*1.005))*(.61*ex(-t*(6+k*2))+.39*ex(-t*(16+k*7)))
    return y*(1-ex(-t*990))
sample('whistle',500,2880,2368,flute)
sample('bass',125,6528,6016,bass)
sample('piano',250,5728,None,keys)
sample('mallet',500,6336,None,lambda t,p:(s(p)*ex(-t*8)+.53*s(4.01*p)*ex(-t*29)+.17*s(7.5*p)*ex(-t*53)+.23*s(2*p)*ex(-t*20))*(1-ex(-t*630)))
sample('kick',0,3072,None,lambda t,p:(s(2*np.pi*(64*t+1.9*(1-ex(-t*60))))+.24*noise(t,800,2300)*ex(-t*138))*ex(-t*24))
sample('rim',0,2112,None,lambda t,p:(.68*noise(t,1250,6900)+.72*s(t*2*np.pi*326)+.4*s(t*2*np.pi*551)+.67*s(t*2*np.pi*1451)*ex(-t*122))*ex(-t*41))
sample('shaker',0,3104,None,lambda t,p:noise(t,4700,7600)*ex(-t*23)*(1-ex(-t*610)))
sample('block',0,1792,None,lambda t,p:(s(t*2*np.pi*857)+.5*s(t*2*np.pi*1371)+.35*noise(t,1700,4200)*ex(-t*112))*ex(-t*52))
sample('bongo',0,3104,None,lambda t,p:(s(2*np.pi*(296*t+.32*(1-ex(-t*137))))+.45*s(t*2*np.pi*471)*ex(-t*29)+.33*noise(t,1000,5400)*ex(-t*129))*ex(-t*29))

# DSP register stream, 15 ms per tick
ram=bytearray(65536)
dsp=bytearray(128)
ptr=0x400
for i,(inst,(hz,data,loop)) in enumerate(bank.items()):
    struct.pack_into('<HH',ram,0x300+i*4,ptr,ptr+(loop or 0)//16*9)
    ram[ptr:ptr+len(data)]=data
    ptr+=len(data)
print('Sample bytes',ptr-1024)
# overall volume, stereo position, ADSR
mix={'whistle':(85,-.03,0xAC,0xB0),'bass':(69,0,0x8e,0xe9),
     'piano':(53,-.57,0x8e,0xe0),'mallet':(54,.53,0x8f,0xe0),
     'kick':(71,0,0x8f,0xe0),
     'rim':(57,.16,0x8f,0xe0),'shaker':(42,-.34,0x8f,0xe0),
     'block':(37,.5,0x8f,0xe0),'bongo':(47,.28,0x8f,0xe0)}
ticks=[{} for _ in range(length)]
on=defaultdict(int)
off=defaultdict(int)
end=[-5]*8
def reg(t,r,v):
    assert 0<=t<length and 0<=r<=127 and -128<=v<256
    ticks[t][r]=v&255
for ch,ins,st,n,ln,vol in sorted(events,key=lambda e:(e[0],e[2])):
    assert end[ch]<st,(ch,ins,st,n,ln,end[ch])
    end[ch]=st+ln
    v=ch*16
    gain,pan,ad,sr=mix[ins]
    if ch==3:pan=.29
    if ins=='whistle':vol*=np.clip(1-.014*(n-74),.82,1.08)
    if ins=='mallet':vol*=np.clip(1-.015*(n-74),.80,1.07)
    def volume(t,amt):
        for j,side in enumerate((1-pan,1+pan)):
            reg(t,v+j,round(.59*gain*vol*amt*np.sqrt(side)))
    volume(st,1.)
    root_hz=bank[ins][0]
    ratio=440*2**((n-69)/12)/root_hz if root_hz else {46:.83,42:1.26,62:1.24,64:.78,77:.72}.get(n,1)
    pitch=round(ratio*2048)
    def bend(t,amount):
        p=round(pitch*amount)
        reg(t,v+2,p&255)
        reg(t,v+3,p>>8)
    bend(st,1)
    reg(st,v+4,list(bank).index(ins))
    reg(st,v+5,ad)
    reg(st,v+6,sr)
    on[st]|=1<<ch
    off[st+ln]|=1<<ch
    if ins=='whistle':
        last=0
        for j,semitones in enumerate(flute_curve(st,ln)):
            if abs(semitones-last)<.0001:continue
            bend(st+j,2**(semitones/12))
            midi_bends[st+j]=round(8192+2048*semitones)
            last=semitones
        if abs(last)>.0001:midi_bends[st+ln]=8192
    # Hardware gain mode gives the notes a curved release before key-off.
    fade={'whistle':(2,30),'bass':(2,30),'piano':(2,30),'mallet':(1,30)}
    if ins=='whistle' and (clock(21*8+5)<=st<23*72 or clock(23*8+6)<=st<24*72):
        fade['whistle']=(1,30)
    if ins in fade:
        dt,spd=fade[ins]
        reg(st+ln-dt,v+7,0xa0+spd)
        reg(st+ln-dt,v+5,0)
    if ins=='shaker' and n==42:
        reg(st+3,v+7,0xbc)
        reg(st+3,v+5,0)
# The player writes a sequence of register pairs per tick, then waits for timer 0.
start=ptr
# Leave static DSP settings in place across notes to fit the larger score in sound RAM.
last_write={}
for j,tick in enumerate(ticks):
    if off[j] or on[j]:tick[0x5c]=off[j]
    if on[j]:tick[0x4c]=on[j]
    for r,value in tick.items():
        if r not in (0x4c,0x5c):
            if last_write.get(r)==value:continue
            last_write[r]=value
        ram[ptr:ptr+2]=bytes([r,value])
        ptr+=2
    ram[ptr]=255
    ptr+=1
ram[ptr]=254
print('Stream bytes',ptr-start+1,'RAM end',hex(ptr))
assert ptr<0xb800
# SPC700 tiny player. Direct page $20/$21 contains stream pointer.
code=bytearray.fromhex('8f 00 f1 8f 78 fa 8f 01 f1 8d 00')
labels={}
branches=[]
def label(key):labels[key]=len(code)
def op(x):code.extend(bytes.fromhex(x))
def jump(hexcode,target):
    op(hexcode)
    branches.append((len(code),target))
    code.append(0)
label('rewind')
code.extend([0x8f,start&255,0x20,0x8f,start>>8,0x21])
label('read')
op('f7 20 3a 20 68 ff')
jump('f0','wait')
op('68 fe')
jump('f0','rewind')
op('c4 f2 f7 20 3a 20 c4 f3')
jump('2f','read')
label('wait')
op('e4 fd')
jump('f0','wait')
jump('2f','read')
for addr,key in branches:code[addr]=(labels[key]-addr-1)&255
ram[0x200:0x200+len(code)]=code
ram[0xf1]=0
dsp[0x5d]=3
dsp[0x0c]=dsp[0x1c]=92
dsp[0x2c]=31
dsp[0x3c]=43
dsp[0x0d]=36
dsp[0x6d]=0xb8
dsp[0x7d]=8
dsp[0x4d]=0b00101101
for i,val in enumerate([2,4,7,11,17,25,32,28]):dsp[0xf+16*i]=val
spc=bytearray(256)
def tag(o,st):spc[o:o+len(st)]=st.encode()
tag(0,'SNES-SPC700 Sound File Data v0.30')
spc[33:37]=bytes([26,26,26,30])
struct.pack_into('<H',spc,37,0x200)
spc[43]=0xef
tag(0x2e,name)
tag(0x4e,'Meadow Trail')
tag(0x7e,'Original score | 48 bars | 2/4')
tag(0xa9,'156')
tag(0xac,'03000')
(root/(name+'.spc')).write_bytes(spc+ram+dsp+bytes(128))
# Editable General MIDI score
def vlq(n):
    v=[n%128]
    n//=128
    while n:
        v.insert(0,128+n%128)
        n//=128
    return bytes(v)
def chunk(tag,s):
    return tag+struct.pack('>I',len(s))+s
def meta(t,s):
    return bytes([255,t])+vlq(len(s))+s
def track(label,ev):
    data=b'\x00'+meta(3,label.encode())
    last=0
    for tick,priority,cmd in sorted(ev):
        data+=vlq(tick-last)+cmd
        last=tick
    data+=vlq(960*bars-last)+meta(47,b'')
    return chunk(b'MTrk',data)
markers={0:'Loop start',4:'Opening variation',8:'Opening theme returns',12:'Voice memo variation',14:'Turnaround',16:'B - Flute theme',20:'Marimba fills',23:'Pickup',24:'Reprise',30:'Flute and marimba harmony',32:'C - Flute arpeggios',40:'C variation',48:'Loop end'}
tracks=[track(name,[(0,0,meta(81,(540000).to_bytes(3,'big'))),(0,0,meta(88,bytes([2,2,24,8]))),(0,0,meta(89,bytes([254,0])))]+[(960*b,0,meta(6,m.encode())) for b,m in markers.items()])]
for ch,label,pg,pan,gain in [(0,'Meadow flute',74,63,106),(1,'Upright bass',32,64,92),(2,'Piano left',3,35,75),(3,'Piano right',3,79,73),(5,'Marimba',12,91,76),(9,'Light percussion',0,64,79)]:
    ev=[(0,0,bytes([176+ch,10,pan])),(0,0,bytes([176+ch,7,gain]))]
    if ch!=9:ev.append((0,0,bytes([192+ch,pg])))
    if ch==0:
        # Set the pitch bend range to four semitones with RPN 0.
        for i,(cc,value) in enumerate([(101,0),(100,0),(6,4),(38,0),(101,127),(100,127)]):
            ev.append((0,-7+i,bytes([176,cc,value])))
        for tick,value in midi_bends.items():
            assert 0<=value<16384
            ev.append((round(tick*40/3),1,bytes([224,value&127,value>>7])))
    for channel,ins,st,n,ln,vol in events:
        if channel!=ch and not(ch==9 and channel>=6):continue
        ev.append((round(st*40/3),2,bytes([144+ch,n,min(127,round((89 if channel==5 else 102)*vol))])))
        ev.append((round((st+ln)*40/3),1,bytes([128+ch,n,0])))
    tracks.append(track(label,ev))
(root/(name+'.mid')).write_bytes(chunk(b'MThd',struct.pack('>HHH',1,len(tracks),480))+b''.join(tracks))
