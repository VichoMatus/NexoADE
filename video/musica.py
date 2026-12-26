"""Compone la música del video:  python3 video/musica.py salida.wav
Los tiempos siguen a guion.js: el problema, la aparición del logo, las funciones y el cierre."""
import sys
import wave
import numpy as np

SR, DURA, LOGO, CIERRE = 44100, 75.0, 8.8, 71.4
COMPAS = (CIERRE - LOGO) / 26
PULSO = COMPAS / 4
azar = np.random.default_rng(7)
mezcla = np.zeros((int(SR * DURA), 2))
eco = np.zeros_like(mezcla)  # Lo que además pasa por la reverberación.


def hz(nota):
    return 440 * 2 ** ((nota - 69) / 12)


def filtro(x, grave=None, agudo=None):
    """Deja pasar lo que está sobre `grave` y bajo `agudo`, con caída suave."""
    n = 2 ** int(np.ceil(np.log2(len(x) * 1.2)))
    f = np.maximum(np.fft.rfftfreq(n, 1 / SR), 1e-3)
    g = np.ones(len(f))
    if agudo:
        g /= np.sqrt(1 + (f / agudo) ** 4)
    if grave:
        g /= np.sqrt(1 + (grave / f) ** 4)
    return np.fft.irfft(np.fft.rfft(x, n) * g, n)[: len(x)]


def convolucion(a, b):
    n = 2 ** int(np.ceil(np.log2(len(a) + len(b))))
    return np.fft.irfft(np.fft.rfft(a, n) * np.fft.rfft(b, n), n)[: len(a)]


def poner(x, t, vol, lado=0.0, sala=0.3):
    i = int(t * SR)
    x = x[: max(0, len(mezcla) - i)]
    est = np.stack([x * np.sqrt((1 - lado) / 2), x * np.sqrt((1 + lado) / 2)], 1) * vol
    mezcla[i : i + len(x)] += est
    eco[i : i + len(x)] += est * sala


def tiempo(d):
    return np.arange(int(d * SR)) / SR


def colchon(notas, t, d, vol, brillo=900, entra=0.5, sale=0.9):
    s = tiempo(d + sale)
    env = np.minimum(1, s / entra) * np.clip((d + sale - s) / sale, 0, 1)
    for lado in (-0.7, 0.7):
        x = sum(2 * ((hz(n) * (1 + lado * c) * s + azar.random()) % 1) - 1 for n in notas for c in (0.0015, 0.004))
        poner(filtro(x, 110, brillo) * env, t, 0.28 * vol / len(notas) ** 0.5, lado, 0.4)


def cuerda(nota, t, vol, lado=0.0):
    s = tiempo(1.6)
    f = hz(nota)
    x = np.sin(2 * np.pi * f * s + 1.6 * np.exp(-s * 9) * np.sin(4 * np.pi * f * s)) * np.exp(-s * 4.2)
    x *= np.minimum(1, s / 0.004)
    poner(x, t, vol, lado, 0.7)
    for n in (1, 2):  # Repeticiones a corchea con puntillo, de lado a lado.
        poner(x, t + n * PULSO * 0.75, vol * 0.33**n, -lado, 0.6)


def bajo(nota, t, d, vol):
    s = tiempo(d)
    x = np.sin(2 * np.pi * hz(nota) * s) + 0.25 * np.sin(4 * np.pi * hz(nota) * s)
    poner(x * np.minimum(1, s / 0.01) * np.clip((d - s) / 0.08, 0, 1) * np.exp(-s * 0.9), t, vol, 0, 0)


def bombo(t, vol):
    s = tiempo(0.35)
    poner(np.sin(2 * np.pi * (48 * s + 5.5 * (1 - np.exp(-s * 28)))) * np.exp(-s * 11) * np.minimum(1, s / 0.002), t, vol, 0, 0.03)


def ruido(t, vol, corte, caida, lado=0.0, sala=0.2):
    s = tiempo(0.3)
    poner(filtro(azar.standard_normal(len(s)), grave=corte) * np.exp(-s * caida), t, vol, lado, sala)


def subida(t, d, vol):
    s = tiempo(d)
    poner(filtro(azar.standard_normal(len(s)), 500, 5000) * (s / d) ** 3, t, vol, 0, 0.5)


# El problema: una nota grave, y un pulso que se apura con el código.
colchon([35, 47, 54], 0, 8.0, 0.30, 420, 1.5, 0.5)
colchon([48], 5.6, 2.5, 0.10, 700, 1.2, 0.4)
t = 0.4
while t < 8.2:
    p = t / 8.2
    ruido(t, 0.03 + 0.05 * p, 5000, 60, 0.4 if int(t * 10) % 2 else -0.4)
    cuerda(59 if p < 0.7 else 60, t, 0.07 + 0.1 * p)
    t += 0.62 - 0.44 * p
subida(6.4, 2.35, 0.16)

# La respuesta: Re, La, Si menor y Sol.
ACORDES = [([50, 57, 62, 66], 38), ([49, 57, 61, 64], 33), ([50, 54, 59, 66], 35), ([50, 55, 59, 62], 31)]
ARPEGIO = [0, 2, 1, 3, 2, 1, 3, 2]
bombo(LOGO, 0.6)
ruido(LOGO, 0.10, 3000, 7, 0, 0.9)
for c in range(26):
    ini, (notas, raiz) = LOGO + c * COMPAS, ACORDES[c % 4]
    tutor, cola = c in (11, 12, 13), c >= 24  # Momentos para respirar.
    colchon(notas, ini, COMPAS, 0.24, 800 if c < 15 else 1150, 0.25, 0.5)
    for i in range(8):
        n = notas[ARPEGIO[i]] + 12
        cuerda(n + (12 if c >= 15 and i in (3, 6) else 0), ini + i * PULSO / 2, 0.2 if i % 4 else 0.26, 0.5 if i % 2 else -0.5)
    if c >= 2:
        for i, d in ((0, 1.4), (1.5, 0.45), (2, 1.4), (3.5, 0.45)):
            bajo(raiz, ini + i * PULSO, d * PULSO, 0.3 if not tutor else 0.2)
    if c >= 2 and not tutor and not cola:
        for i in range(4):
            bombo(ini + i * PULSO, 0.5)
            ruido(ini + (i + 0.5) * PULSO, 0.035, 7500, 38, 0.3)
        if c >= 5:
            for i in (1, 3):
                ruido(ini + i * PULSO, 0.055, 1500, 20, 0, 0.5)
        if c >= 15:
            for i in range(16):
                ruido(ini + i * PULSO / 4, 0.012, 9000, 60, -0.3)
subida(LOGO + 13 * COMPAS, COMPAS, 0.07)
subida(LOGO + 24 * COMPAS, 2 * COMPAS, 0.09)

# El cierre queda resonando con el logo.
bombo(CIERRE, 0.55)
bajo(38, CIERRE, 3.0, 0.26)
colchon([50, 57, 62, 66, 69], CIERRE, 1.4, 0.30, 1300, 0.05, 2.1)
for i, n in enumerate((62, 66, 69, 74, 78)):
    cuerda(n, CIERRE + i * PULSO / 4, 0.16, (-0.5, 0.5)[i % 2])

s = tiempo(2.2)
for k in (0, 1):
    sala = filtro(azar.standard_normal(len(s)) * np.exp(-s * 3.2), 150, 4500)
    mezcla[:, k] += convolucion(eco[:, k], sala / np.sqrt((sala**2).sum())) * 0.3
fin = np.arange(len(mezcla)) / SR
mezcla *= (np.minimum(1, fin / 0.3) * np.clip((DURA - fin) / 1.2, 0, 1))[:, None]
mezcla = np.tanh(mezcla / np.abs(mezcla).max() * 1.6)
mezcla *= 0.488 / np.abs(mezcla).max()
with wave.open(sys.argv[1], "wb") as w:
    w.setnchannels(2), w.setsampwidth(2), w.setframerate(SR)
    w.writeframes((mezcla * 32767).astype("<i2").tobytes())
