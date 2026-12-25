"""Generate Tailwind's SPC and General MIDI files in build/ using snes.py.

The score is defined in Python. Bar indexes start at zero. Each row has eight
sixteenth-note positions in 2/4. The final arrangement is assembled before
flute_curve(). The instrument bank and player live in snes.py.
"""
import numpy as np
from pathlib import Path
from snes import note, write_score
root = Path(__file__).resolve().parent / 'build'
root.mkdir(exist_ok=True)
name='Meadow Trail - Tailwind'
bars=48
length=72*bars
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


markers={0:'Loop start',4:'Opening variation',8:'Opening theme returns',12:'Voice memo variation',14:'Turnaround',16:'B - Flute theme',20:'Marimba fills',23:'Pickup',24:'Reprise',30:'Flute and marimba harmony',32:'C - Flute arpeggios',40:'C variation',48:'Loop end'}
short_releases = {st for _,ins,st,*_ in events if ins=='whistle' and
                  (clock(21*8+5)<=st<23*72 or clock(23*8+6)<=st<24*72)}
write_score(root, name, events, flute_curve, markers, bars=bars, sharps=-2,
            ticks_per_beat=36, timer=120, short_releases=short_releases)
