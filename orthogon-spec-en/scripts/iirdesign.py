"""Quadrature allpass pair design (bireciprocal elliptic half-band, shifted by fs/4).
Band of 90-degree accuracy: [fe, fs/2 - fe]."""
import numpy as np
from math import tan, pi, exp, sin, cos, sqrt, asin
from scipy.special import ellipk, ellipkm1
def modulus_nome(fe, fs):
    k = tan(pi/4 - pi*fe/fs)**2
    m1 = 1 - k*k
    q = exp(-pi*ellipk(m1)/ellipkm1(m1))
    return k, q
def theta_ratio_modulus(q1):
    # k1 = (theta2/theta3)^2 for nome q1
    th2 = 2*sum(q1**((m+0.5)**2) for m in range(0,60))
    th3 = 1+2*sum(q1**(m*m) for m in range(1,60))
    return (th2/th3)**2
def ripple_rad(n, fe, fs):
    k,q = modulus_nome(fe,fs); N=2*n+1
    k1 = theta_ratio_modulus(q**N)
    return 2*asin(sqrt(k1/(1+k1)))
def coefficients(n, fe, fs):
    k,q = modulus_nome(fe,fs); N=2*n+1; c=[]
    for i in range(1,n+1):
        num = 2*q**0.25*sum((-1)**m * q**(m*(m+1)) * sin((2*m+1)*i*pi/N) for m in range(0,60))
        den = 1 + 2*sum((-1)**m * q**(m*m) * cos(2*m*i*pi/N) for m in range(1,60))
        w = num/den; w2 = w*w
        x = sqrt((1-w2*k)*(1-w2/k))/(1+w2)
        c.append((1-x)/(1+x))
    c=sorted(c)
    return c[0::2], c[1::2]   # (U path: no delay), (V path: with z^-1)
def resp(cs, w, delay):
    z=np.exp(1j*w); H=np.ones_like(z)
    for c in cs: H*=(c - z**-2)/(1 - c*z**-2)
    return H*(z**-1 if delay else 1)
def groupdelay(cs, w, delay):
    # analytic group delay of (c - z^-2)/(1 - c z^-2): derivative of phase, numeric
    dw=1e-7
    p1=np.unwrap(np.angle(resp(cs,w-dw,delay))); p2=np.unwrap(np.angle(resp(cs,w+dw,delay)))
    return -(np.angle(np.exp(1j*(p2-p1))))/(2*dw)
def n_required(eps_deg, fe, fs):
    k,q = modulus_nome(fe,fs)
    n=1
    while np.degrees(ripple_rad(n,fe,fs))>eps_deg: n+=1
    return n
