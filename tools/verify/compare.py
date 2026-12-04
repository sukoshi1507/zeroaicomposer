import sys, wave, numpy as np
S=sys.argv[1]
def load(p, rate):
    if p.endswith('.wav'):
        w=wave.open(p); rate=w.getframerate(); x=np.frombuffer(w.readframes(w.getnframes()),'<i2').astype(float)
    else: x=np.fromfile(p,'<i2').astype(float)
    return x, rate
def chroma(x, rate, hop=0.05, win=0.1):
    n=int(win*rate); h=hop*rate; N=1<<int(np.ceil(np.log2(n*4)))
    freqs=np.fft.rfftfreq(N,1/rate)
    midi=np.arange(40,97); out=[]
    i=0
    while int(i*h)+n<=len(x):
        seg=x[int(i*h):int(i*h)+n]; seg=(seg-seg.mean())*np.hanning(n)
        m=np.abs(np.fft.rfft(seg,N))
        v=np.array([m[(freqs>=440*2**((k-69.5)/12))&(freqs<440*2**((k-68.5)/12))].max(initial=0) for k in midi])
        out.append(v); i+=1
    return np.array(out)
def sim(a,b):
    best=(-1,0)
    for lag in range(-40,41):
        x=a[max(0,lag):]; y=b[max(0,-lag):]; n=min(len(x),len(y),400)
        x,y=x[:n],y[:n]
        c=(x*y).sum()/np.sqrt((x*x).sum()*(y*y).sum()+1e-9)
        if c>best[0]: best=(c,lag)
    x=a[max(0,best[1]):]; y=b[max(0,-best[1]):]; n=min(len(x),len(y),400)
    per=[(p*q).sum()/np.sqrt((p*p).sum()*(q*q).sum()+1e-9) for p,q in zip(x[:n],y[:n]) if (p*p).sum()>0 and (q*q).sum()>0]
    return best[0], best[1]*0.05, np.median(per), np.percentile(per,10)
cases=[('nes',['gme_nes:22050','nestopia:48000','mesen:44100']),('gameboy',['gme_gameboy:22050','gambatte:32768','sameboy:384000']),('megadrive',['gme_megadrive:22050']),('mastersystem',['gme_mastersystem:22050'])]
mine={}
for name,refs in cases:
    a=chroma(*load(f'{S}/samples/console_{name}.wav',0)); mine[name]=a
    for r in refs:
        f,rate=r.split(':'); x,rate=load(f'{S}/ref/{f}.raw',int(rate))
        b=chroma(x,rate); c,lag,med,low=sim(a,b)
        print(f'{name:13s} vs {f:18s} overall {c:.3f} lag {lag:+.2f}s  per-window median {med:.3f} p10 {low:.3f}  peak {np.abs(x).max():.0f}')
# control: unrelated pairs
print('control nes-vs-md', sim(mine['nes'], chroma(*load(f'{S}/samples/long_bontempi.wav',0)))[0])
def ref(f,r): return chroma(*load(f'{S}/ref/{f}.raw',r))
g,n,m=ref('gme_nes',22050),ref('nestopia',48000),ref('mesen',44100)
for k,(p,q) in {'gme/nestopia':(g,n),'gme/mesen':(g,m),'nestopia/mesen':(n,m)}.items():
    c,lag,med,low=sim(p,q); print(f'{k:16s} {c:.3f} median {med:.3f} p10 {low:.3f}')
# level of bands: share of energy by register, mine against mesen
def bands(f,r):
    x,r=load(f,r); X=np.abs(np.fft.rfft(x-x.mean()))**2; fr=np.fft.rfftfreq(len(x),1/r)
    e=[X[(fr>=a)&(fr<b)].sum() for a,b in [(40,150),(150,400),(400,1000),(1000,2500),(2500,10000)]]; t=sum(e); return ' '.join(f'{v/t*100:5.1f}' for v in e)
print('bands %  40-150 150-400 400-1k 1k-2.5k 2.5k-10k')
for name,refs in cases:
    print(f'{name:14s} mine     ',bands(f'{S}/samples/console_{name}.wav',0))
    for r in refs:
        f,rate=r.split(':'); print(f'{"":14s} {f:9s}',bands(f'{S}/ref/{f}.raw',int(rate)))
