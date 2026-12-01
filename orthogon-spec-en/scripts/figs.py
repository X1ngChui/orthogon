import numpy as np
from style import plt, C
from scipy import signal
from iirdesign import coefficients, resp, groupdelay, ripple_rad
from firdesign import hilbert_fir, kaiser_beta
from lr import lr_sections, lr_allpass
FIG='../fig/'
def logx(ax):
    ax.set_xscale('log'); ax.grid(True,which='both')
    ax.xaxis.set_major_formatter(plt.FuncFormatter(lambda v,p: f'{v:g}'))
# ---------- Fig 1: delay-based vs quadrature
f=np.geomspace(20,2000,4000); w=2*np.pi*f; tau=5e-3
fig,ax=plt.subplots(1,2,figsize=(6.3,2.3))
mono_haas=20*np.log10(np.maximum(abs(1+np.exp(-1j*w*tau))/2,1e-6))
ax[0].plot(f,mono_haas,color=C[1],label=r'Haas, $\tau=5$ ms')
ax[0].plot(f,0*f,color=C[0],label=r'quadrature, $\lambda=0$')
ax[0].plot(f,0*f+20*np.log10(np.sqrt(0.5)),color=C[0],ls='--',label=r'quadrature, $\lambda=1$')
ax[0].set_ylim(-30,4); ax[0].set_xlim(20,2000); logx(ax[0])
ax[0].set_xlabel('frequency (Hz)'); ax[0].set_ylabel('mono fold-down gain (dB)'); ax[0].set_title('(a) mono fold-down',fontsize=9)
ax[0].legend(loc='lower left',frameon=True)
Lm=20*np.log10(np.maximum(abs(1+np.exp(-1j*w*tau)),1e-6)); Rm=20*np.log10(np.maximum(abs(1-np.exp(-1j*w*tau)),1e-6))
ax[1].plot(f,Lm,color=C[1],label=r'side delay: $|L|$'); ax[1].plot(f,Rm,color=C[3],label=r'side delay: $|R|$')
ax[1].plot(f,0*f+10*np.log10(2),color=C[0],label=r'quadrature: $|L|=|R|$')
ax[1].set_ylim(-30,10); ax[1].set_xlim(20,2000); logx(ax[1])
ax[1].set_xlabel('frequency (Hz)'); ax[1].set_ylabel('channel gain (dB)'); ax[1].set_title(r'(b) per-channel magnitude, $|S|=|M|$',fontsize=9)
ax[1].legend(loc='lower left',frameon=True)
fig.tight_layout(); fig.savefig(FIG+'fig_compare.pdf')
# ---------- Fig 2: level laws
th=np.linspace(0,90,200); c=np.cos(np.radians(th)/2)
fig,ax=plt.subplots(1,2,figsize=(6.3,2.3))
for lam,col in zip((0,0.5,1),C):
    ax[0].plot(th,lam*20*np.log10(c),color=col,label=rf'$\lambda={lam:g}$')
    ax[1].plot(th,(1-lam)*(-20*np.log10(c)),color=col,label=rf'$\lambda={lam:g}$')
for a,t in zip(ax,('(a) mono fold-down level','(b) stereo power')):
    a.set_xlabel(r'width $\theta$ (degrees)'); a.set_title(t,fontsize=9); a.grid(True); a.set_xlim(0,90); a.set_xticks([0,15,30,45,60,75,90]); a.legend(frameon=True)
ax[0].set_ylabel('dB re. dual mono'); ax[0].set_ylim(-3.3,0.3); ax[1].set_ylim(-0.3,3.3)
fig.tight_layout(); fig.savefig(FIG+'fig_levels.pdf')
# ---------- Fig 3: FIR amplitude near DC
fs=48000; NF=1<<21
fig,ax=plt.subplots(1,2,figsize=(6.3,2.3))
designs=[(3123,0.0,r'$N=3123$, rectangular'),(5871,kaiser_beta(-20*np.log10(1-10**(-0.1/20))),r'$N=5871$, Kaiser $\beta=3.26$'),(8695,kaiser_beta(-20*np.log10(1-10**(-0.01/20))),r'$N=8695$, Kaiser $\beta=5.52$')]
for (N,b,lab),col in zip(designs,C):
    h=hilbert_fir(N,b); D=(N-1)//2; H=np.fft.rfft(h,NF); k=np.arange(len(H)); A=np.real(1j*H*np.exp(1j*2*np.pi*k/NF*D)); ff=k*fs/NF
    m=(ff>=1)&(ff<=200)
    ax[0].plot(ff[m],20*np.log10(np.maximum(A[m],1e-6)),color=col,label=lab)
    ax[1].plot(ff[m],np.degrees(2*np.arctan(A[m])),color=col)
ax[0].axvline(20,color='k',lw=0.6,ls=':'); ax[1].axvline(20,color='k',lw=0.6,ls=':')
logx(ax[0]); logx(ax[1]); ax[0].set_xlim(1,200); ax[1].set_xlim(1,200)
ax[0].set_ylim(-20,1); ax[0].set_ylabel(r'$20\log_{10}A(\omega)$ (dB)'); ax[0].set_xlabel('frequency (Hz)'); ax[0].set_title(r'(a) Hilbert amplitude, $f_s=48$ kHz',fontsize=9)
ax[0].legend(loc='lower right',frameon=True)
ax[1].set_ylim(0,95); ax[1].set_yticks([0,15,30,45,60,75,90]); ax[1].set_ylabel(r'effective width $\Theta_{\mathrm{eff}}$ (deg)'); ax[1].set_xlabel('frequency (Hz)'); ax[1].set_title(r'(b) effective width at $\theta=90^\circ$, $\lambda=0$',fontsize=9)
fig.tight_layout(); fig.savefig(FIG+'fig_fir.pdf')
# ---------- Fig 4: IIR phase error and group delay
fig,ax=plt.subplots(1,2,figsize=(6.3,2.3))
f=np.geomspace(2,23990,30000); w=2*np.pi*f/fs
for n,col in ((8,C[1]),(12,C[0])):
    U,V=coefficients(n,10,fs)
    d=np.degrees(np.angle(resp(V,w,True)/resp(U,w,False)))+90
    ax[0].plot(f,d,color=col,label=rf'$n={n}$, $\varepsilon={np.degrees(ripple_rad(n,10,fs)):.3f}^\circ$')
ax[0].axvline(10,color='k',lw=0.6,ls=':'); ax[0].axvline(fs/2-10,color='k',lw=0.6,ls=':')
logx(ax[0]); ax[0].set_xlim(2,24000); ax[0].set_ylim(-1.5,1.5)
ax[0].set_xlabel('frequency (Hz)'); ax[0].set_ylabel(r'$\arg(V/U)+90^\circ$ (deg)'); ax[0].set_title(r'(a) quadrature error, $f_e=10$ Hz',fontsize=9); ax[0].legend(loc='lower center',frameon=True)
U,V=coefficients(12,10,fs); f2=np.geomspace(10,2000,600); w2=2*np.pi*f2/fs
gU=groupdelay(U,w2,False)*1000/fs
# with LR4 focus at 30 Hz: add group delay of the LR allpass
from lr import gd_ap; gA=gd_ap(30,fs,f2)
ax[1].plot(f2,gU,color=C[0],label=r'$U$ (reference path)')
ax[1].plot(f2,gU+gA*1000/fs,color=C[2],label=r'$U\cdot P_{30}$ (with focus, $f_L=30$ Hz)')
logx(ax[1]); ax[1].set_xlim(10,2000); ax[1].set_ylim(0,40)
ax[1].set_xlabel('frequency (Hz)'); ax[1].set_ylabel('group delay (ms)'); ax[1].set_title('(b) dispersion of the mid path',fontsize=9); ax[1].legend(frameon=True)
fig.tight_layout(); fig.savefig(FIG+'fig_iir.pdf')
# ---------- Fig 5: focus ILD naive vs LR
f=np.geomspace(5,20000,20000); w=2*np.pi*f/fs
Uf=resp(U,w,False); Vf=resp(V,w,True)
bh,ah=signal.butter(4,30,'high',fs=fs); bl,al=signal.butter(4,250,'low',fs=fs)
_,G1=signal.freqz(bh,ah,worN=f,fs=fs); _,G2=signal.freqz(bl,al,worN=f,fs=fs); G=G1*G2
il_naive=20*np.log10(abs(Uf+Vf*G)/abs(Uf-Vf*G))
from lr import lr_resp
_,HP,P1=lr_resp(30,fs,f); LP,_,P2=lr_resp(250,fs,f)
M=Uf*P1*P2; S=Vf*HP*LP; il_lr=20*np.log10(abs(M+S)/abs(M-S))
fig,ax=plt.subplots(1,1,figsize=(6.3,2.3))
ax.plot(f,np.maximum(abs(il_naive),1e-5),color=C[1],label='naive: Butterworth-4 band filter on $S$ only')
ax.plot(f,np.maximum(abs(il_lr),1e-5),color=C[0],label='Linkwitz--Riley focus with reference allpass')
ax.set_yscale('log'); logx(ax); ax.set_xlim(5,20000); ax.set_ylim(1e-4,300)
ax.set_xlabel('frequency (Hz)'); ax.set_ylabel(r'$|\mathrm{ILD}|$ (dB)'); ax.legend(loc='upper right',frameon=True,fontsize=8)
fig.tight_layout(); fig.savefig(FIG+'fig_focus.pdf')
print("naive max",abs(il_naive).max(),"lr max",abs(il_lr).max())
