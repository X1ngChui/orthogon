import numpy as np
from scipy import signal
def bw2(fc,fs,kind):
    return signal.butter(2,fc,kind,fs=fs)
def ap2(fc,fs):
    b,a=bw2(fc,fs,'low'); return a[::-1].copy(), a
def H(ba,f,fs):
    return signal.freqz(ba[0],ba[1],worN=f,fs=fs)[1]
def lr_resp(fc,fs,f):
    """returns (LP_LR4, HP_LR4, AP) responses via cascaded biquads"""
    lp=H(bw2(fc,fs,'low'),f,fs)**2; hp=H(bw2(fc,fs,'high'),f,fs)**2; ap=H(ap2(fc,fs),f,fs)
    return lp,hp,ap
def gd_ap(fc,fs,f):
    return signal.group_delay(ap2(fc,fs),w=f,fs=fs)[1]
# kept for compatibility
def lr_sections(fc,fs,kind):
    b,a=bw2(fc,fs,kind); return np.convolve(b,b),np.convolve(a,a)
def lr_allpass(fc,fs):
    return ap2(fc,fs)
