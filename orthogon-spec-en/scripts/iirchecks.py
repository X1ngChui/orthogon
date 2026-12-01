import numpy as np
from iirdesign import *
fs=48000
print("group delay of U (ms) at 30/40/60/100 Hz; n chosen for eps<=0.1deg")
for fe in (5,10,15,20,30):
    n=n_required(0.1,fe,fs); U,V=coefficients(n,fe,fs)
    w=2*np.pi*np.array([30,40,60,100])/fs
    g=groupdelay(U,w,False)*1000/fs
    print(fe,n," ".join(f"{x:6.2f}" for x in g), " eps",round(np.degrees(ripple_rad(n,fe,fs)),4))
# lower bound check: max over [0,we] of |tauV - tauU| >= (pi/2 - eps)/we
n=12; fe=10; U,V=coefficients(n,fe,fs)
w=np.linspace(1e-6,2*np.pi*fe/fs,20000)
dg=groupdelay(V,w,True)-groupdelay(U,w,False)
print("max |dtau| on [0,we] samples", np.max(np.abs(dg)), "bound", (np.pi/2-ripple_rad(n,fe,fs))/(2*np.pi*fe/fs))
# f32 vs f64 time-domain simulation
def run(cs,x,delay,dt):
    y=x.astype(dt)
    for c in cs:
        c=dt(c); out=np.zeros_like(y); x1=x2=y1=y2=dt(0)
        for i in range(len(y)):
            v=c*(y[i]+y2)-x2   # y[n]=c(x[n]+y[n-2])-x[n-2]
            out[i]=v; x2=x1; x1=y[i]; y2=y1; y1=v
        y=out
    if delay: y=np.concatenate([[dt(0)],y[:-1]])
    return y
t=np.arange(int(fs*1.0)); x=0.5*np.sin(2*np.pi*40*t/fs)+0.25*np.sin(2*np.pi*55*t/fs)
for dt in (np.float32,):
    u32=run(U,x,False,np.float32).astype(np.float64); u64=run(U,x,False,np.float64)
    v32=run(V,x,True,np.float32).astype(np.float64); v64=run(V,x,True,np.float64)
    e=np.concatenate([u32-u64,v32-v64]); print("f32 error rms dBFS", 20*np.log10(np.sqrt(np.mean(e**2))), "peak", 20*np.log10(np.abs(e).max()))
# coefficient quantization to f32
Uq=[float(np.float32(c)) for c in U]; Vq=[float(np.float32(c)) for c in V]
f=np.geomspace(fe,fs/2-fe,40000); w=2*np.pi*f/fs
d=np.degrees(np.angle(resp(Vq,w,True)/resp(Uq,w,False)))+90
print("eps with f32 coefs", abs(d).max())
