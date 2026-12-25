"""Shared BRR instrument bank, SPC700 player and General MIDI export for 2/4 scores."""
from collections import defaultdict
import math
import struct

import numpy as np
from scipy import signal


def note(pitch):
    """Return a MIDI note number for a pitch like F#4 or a percussion key."""
    if isinstance(pitch, int):
        return pitch
    natural = (int(pitch[-1]) + 1) * 12 + "C D EF G A B".index(pitch[0])
    return natural + pitch.count("#") - pitch.count("b")


rng = np.random.default_rng(7461)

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
def make_sample(hz,length,loop,formula):
    t=np.arange(length)/16000
    y=formula(t,2*np.pi*t*hz)
    if loop is None:y[-160:]*=np.linspace(1,0,160)
    return hz,brr(y,loop),loop


def sample(inst,hz,length,loop,formula):
    bank[inst] = make_sample(hz,length,loop,formula)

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


def write_score(root, name, events, flute_curve, markers, *, bars, sharps,
                ticks_per_beat, timer, short_releases=(), samples=None, midi_parts=None):
    """Timer 0 counts in 125 microsecond units. Use the same clock for MIDI and SPC."""
    length = 2 * bars * ticks_per_beat
    beat_us = 125 * timer * ticks_per_beat
    midi_bends = {}
    ram=bytearray(65536)
    dsp=bytearray(128)
    ptr=0x400
    # A score can substitute samples for the stock instrument slots.
    instruments = bank if samples is None else samples
    for i,(inst,(hz,data,loop)) in enumerate(instruments.items()):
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
        root_hz=instruments[ins][0]
        ratio=440*2**((n-69)/12)/root_hz if root_hz else {46:.83,42:1.26,62:1.24,64:.78,77:.72}.get(n,1)
        pitch=round(ratio*2048)
        def bend(t,amount):
            p=round(pitch*amount)
            reg(t,v+2,p&255)
            reg(t,v+3,p>>8)
        bend(st,1)
        reg(st,v+4,list(instruments).index(ins))
        reg(st,v+5,ad)
        reg(st,v+6,sr)
        on[st]|=1<<ch
        off[st+ln]|=1<<ch
        if ch==0:
            last=0
            for j,semitones in enumerate(flute_curve(st,ln)):
                if abs(semitones-last)<.0001:continue
                bend(st+j,2**(semitones/12))
                midi_bends[st+j]=round(8192+2048*semitones)
                last=semitones
            if abs(last)>.0001:midi_bends[st+ln]=8192
        # Hardware gain mode gives the notes a curved release before key-off.
        fade={'whistle':(2,30),'bass':(2,30),'piano':(2,30),'mallet':(1,30)}
        if ins=='whistle' and st in short_releases:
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
    code=bytearray.fromhex(f'8f 00 f1 8f {timer:02x} fa 8f 01 f1 8d 00')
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
    tag(0x7e,f'Original score | {bars} bars | 2/4')
    tag(0xa9,f'{math.ceil(3 * length * timer / 8000):03d}')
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
    tracks=[track(name,[(0,0,meta(81,beat_us.to_bytes(3,'big'))),(0,0,meta(88,bytes([2,2,24,8]))),(0,0,meta(89,bytes([sharps & 255,0])))]+[(960*b,0,meta(6,m.encode())) for b,m in markers.items()])]
    if midi_parts is None:
        midi_parts = [
            (0,'Meadow flute',74,63,106), (1,'Upright bass',32,64,92),
            (2,'Piano left',3,35,75), (3,'Piano right',3,79,73),
            (5,'Marimba',12,91,76), (9,'Light percussion',0,64,79),
        ]
    for ch,label,pg,pan,gain in midi_parts:
        ev=[(0,0,bytes([176+ch,10,pan])),(0,0,bytes([176+ch,7,gain]))]
        if ch!=9:ev.append((0,0,bytes([192+ch,pg])))
        if ch==0:
            # Set the pitch bend range to four semitones with RPN 0.
            for i,(cc,value) in enumerate([(101,0),(100,0),(6,4),(38,0),(101,127),(100,127)]):
                ev.append((0,-7+i,bytes([176,cc,value])))
            for tick,value in midi_bends.items():
                assert 0<=value<16384
                ev.append((round(tick*480/ticks_per_beat),1,bytes([224,value&127,value>>7])))
        for channel,ins,st,n,ln,vol in events:
            if channel!=ch and not(ch==9 and channel>=6):continue
            ev.append((round(st*480/ticks_per_beat),2,bytes([144+ch,n,min(127,round((89 if channel==5 else 102)*vol))])))
            ev.append((round((st+ln)*480/ticks_per_beat),1,bytes([128+ch,n,0])))
        tracks.append(track(label,ev))
    (root/(name+'.mid')).write_bytes(chunk(b'MThd',struct.pack('>HHH',1,len(tracks),480))+b''.join(tracks))
