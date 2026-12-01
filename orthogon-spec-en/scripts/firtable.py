import numpy as np
from firdesign import hilbert_fir, kaiser_beta
NFFT=1<<21
def amp_full(h):
    N=len(h); D=(N-1)//2
    H=np.fft.rfft(h,NFFT); k=np.arange(len(H)); w=2*np.pi*k/NFFT
    return np.real(1j*H*np.exp(1j*w*D))   # A(w), H = -j A e^{-jwD}
def ok(N,b,fe,fs,d):
    A=amp_full(hilbert_fir(N,b)); f=np.arange(len(A))*fs/NFFT
    m=(f>=fe)&(f<=fs/2-fe); return np.max(np.abs(A[m]-1))<=d
def req(fe,d_db,fs):
    d=1-10**(-d_db/20); b=kaiser_beta(-20*np.log10(d))
    N=101
    while not ok(N,b,fe,fs,d): N=int(N*1.1)|1
    lo=int(N/1.1)|1
    for M in range(lo,N+1,2):
        if ok(M,b,fe,fs,d):
            # require it stays ok for a few longer lengths too (robustness)
            if all(ok(M+2*j,b,fe,fs,d) for j in (1,2,3)): return M,b
    return N,b
if __name__=="__main__":
    import sys
    fs=48000
    for fe in (20,):
      for d_db in (1.0,0.5,0.1,0.01):
        N,b=req(fe,d_db,fs); D=(N-1)//2
        print(fe,d_db,"N",N,"beta",round(b,3),"c",round(D/fs*fe,4),"lat ms",round(1000*D/fs,1),flush=True)
