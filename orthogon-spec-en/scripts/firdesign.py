import numpy as np
def kaiser_beta(A):
    if A>50: return 0.1102*(A-8.7)
    if A>=21: return 0.5842*(A-21)**0.4+0.07886*(A-21)
    return 0.0
def hilbert_fir(N, beta):
    assert N%2==1
    D=(N-1)//2; n=np.arange(N)-D; h=np.zeros(N); o=(n%2!=0)
    h[o]=2/(np.pi*n[o]); return h*np.kaiser(N,beta)
def amplitude(h, f, fs):
    # real amplitude A(w) with H = -j A(w) e^{-jwD}
    N=len(h); D=(N-1)//2; m=np.arange(1,D+1)
    w=2*np.pi*np.asarray(f)/fs
    # h[D+m] = -h[D-m]; H e^{jwD} = sum h[D+m](e^{-jwm}-e^{jwm}) = -2j sum h[D+m] sin(wm)
    return 2*np.sin(np.outer(w,m))@h[D+m]
def edge(h, fs, delta, fmin=0.5):
    f=np.geomspace(fmin,fs/4,20000); A=amplitude(h,f,fs)
    bad=np.abs(A-1)>delta
    if not bad.any(): return fmin
    return f[np.where(bad)[0].max()+1] if bad.argmax()<len(f)-1 else None
