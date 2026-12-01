import numpy as np
from lr import lr_resp
def focus_W(f,fs,fL,fH):
    W=np.ones_like(f,dtype=float)
    if fL: _,hp,ap=lr_resp(fL,fs,f); W=W*np.real(hp/ap)
    if fH: lp,_,ap=lr_resp(fH,fs,f); W=W*np.real(lp/ap)
    return W
def kernels(N,beta,fs,fL,fH,Lfft=None):
    D=(N-1)//2; Lfft=Lfft or 1<<int(np.ceil(np.log2(8*N)))
    k=np.arange(Lfft//2+1); f=k*fs/Lfft
    f_eval=np.maximum(f,1e-9)
    W=focus_W(f_eval,fs,fL,fH)
    if fL: W[0]=0.0
    Wa=W.copy()
    Wb=-1j*W.copy(); Wb[0]=0; Wb[-1]=0
    a=np.fft.irfft(Wa,Lfft); b=np.fft.irfft(Wb,Lfft)
    idx=(np.arange(N)-D)%Lfft
    win=np.kaiser(N,beta)
    return a[idx]*win, b[idx]*win, D
if __name__=="__main__":
    fs=48000; N=5871; beta=3.255
    a,b,D=kernels(N,beta,fs,30,250)
    print("sym err a",np.abs(a-a[::-1]).max(),"antisym err b",np.abs(b+b[::-1]).max())
    NF=1<<20; k=np.arange(NF//2+1); f=k*fs/NF; ph=np.exp(1j*2*np.pi*k/NF*D)
    A=np.real(np.fft.rfft(a,NF)*ph); B=np.real(1j*np.fft.rfft(b,NF)*ph)
    W=focus_W(np.maximum(f,1e-9),fs,30,250)
    for lo,hi in ((10,1000),(20,24000),(1,24000)):
        m=(f>=lo)&(f<=hi); print(lo,hi,"max|A-W|",np.abs(A-W)[m].max(),"max|B-W|",np.abs(B-W)[m].max())
