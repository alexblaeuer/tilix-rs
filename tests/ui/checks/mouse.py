"""Selecting, pasting, scrolling, hiding the pointer, and the focus after the menu."""
from harness import *
start()
launch('-w', '/usr')
P = prof()
w = main_win()

def mouse():
    typ('clear; echo; echo alpha beta\n')
    time.sleep(0.4)
    a, b = (cell(0, 1), cell(4, 1))
    a = (a[0] - 4, a[1])
    move(*a)
    btn(1)
    move(b[0] + 4, b[1], 10, a)
    btn(0)
    time.sleep(0.4)
    shot('sel')
    typ('echo ')
    x = cell(30, 10)
    click(*x, b=2)
    time.sleep(0.4)
    typ(f' > {S}/mid\n')
    time.sleep(0.5)
    got = open(S + '/mid').read().strip() if os.path.exists(S + '/mid') else None
    check('select by dragging and middle-click paste', got == 'alpha', got)
    click(*cell(7, 1), n=2)
    typ('echo ')
    click(*x, b=2)
    typ(f' > {S}/mid2\n')
    time.sleep(0.5)
    got = open(S + '/mid2').read().strip()
    check('double click selects a word', got == 'beta', got)
    typ('clear; seq 300\n')
    time.sleep(0.6)
    move(*x)
    time.sleep(1)
    shot('s0')
    scroll(-5)
    shot('s1')
    scroll(10)
    shot('s2')
    import hashlib
    from PIL import Image
    H = lambda n: hashlib.md5(Image.open(f'{S}/{n}.png').crop((int(w['x']) + 5, int(w['y']) + 85, int(w['x']) + 200, int(w['y']) + 560)).tobytes()).hexdigest()
    check('wheel scrolls back and forth', H('s0') != H('s1') and H('s0') == H('s2'))
    sx = w['x'] + w['w'] - 6
    move(sx - 30, w['y'] + 500)
    move(sx, w['y'] + 590, 5, (sx - 30, w['y'] + 500))
    time.sleep(0.5)
    shot('sb')
    btn(1)
    move(sx, w['y'] + 100, 15, (sx, w['y'] + 590))
    time.sleep(0.3)
    btn(0)
    time.sleep(0.4)
    move(*x)
    time.sleep(0.4)
    shot('s3')
    check('dragging the scrollbar', H('s3') != H('s0'))
    typ('\n')

def xblank():
    import ctypes as C
    X = C.CDLL('libX11.so.6')
    F = C.CDLL('libXfixes.so.3')
    X.XOpenDisplay.restype = C.c_void_p

    class I(C.Structure):
        _fields_ = [('x', C.c_short), ('y', C.c_short), ('w', C.c_ushort), ('h', C.c_ushort), ('xh', C.c_ushort), ('yh', C.c_ushort), ('s', C.c_ulong), ('p', C.POINTER(C.c_ulong))]
    F.XFixesGetCursorImage.restype = C.POINTER(I)
    F.XFixesGetCursorImage.argtypes = [C.c_void_p]
    i = F.XFixesGetCursorImage(X.XOpenDisplay(None)).contents
    return not any((i.p[k] >> 24 & 255 for k in range(i.w * i.h)))

def hide():
    gset(SET, 'auto-hide-mouse', 'true')
    typ('clear\n')
    move(*cell(40, 12))
    move(*cell(41, 12))
    time.sleep(0.5)
    blank0 = MODE == 'x11' and xblank()
    shot('c1', True)
    shot('c1n')
    typ('abc')
    time.sleep(0.4)
    shot('c2', True)
    shot('c2n')
    import PIL.Image as I, PIL.ImageChops as C
    d = lambda a, b: C.difference(I.open(f'{S}/{a}.png').convert('RGB'), I.open(f'{S}/{b}.png').convert('RGB')).getbbox()
    a, b = (d('c1', 'c1n'), d('c2', 'c2n')) if MODE == 'wayland' else (not blank0, not xblank())
    check('pointer hides while typing', a and (not b), (a, b))
    move(*cell(45, 14))
    time.sleep(0.3)
    shot('c3', True)
    shot('c3n')
    check('pointer returns when moved', d('c3', 'c3n') if MODE == 'wayland' else not xblank())
    key('ctrl+u')

def menu():
    m = [n for n in find('Menu', 'toggle button')][0]

    def foc():
        return [(n['role'], n['name']) for n in tree() if n['focus']]
    click(*at(m))
    time.sleep(0.6)
    shot('menu')
    click(*cell(40, 12))
    time.sleep(1)
    shot('mo')
    r = foc()
    typ('  ')
    check('click outside the menu: keyboard back in the terminal', sh('echo k', t=3) == 'k', r)
    click(*at(m))
    time.sleep(0.6)
    key('esc')
    time.sleep(1)
    shot('me')
    r = foc()
    typ('  ')
    check('Esc in the menu: keyboard back in the terminal', r and r[0][0] != 'toggle button' and (sh('echo k', t=3) == 'k'), r)
run(mouse, hide, menu)
