"""Dead keys of the Swiss keyboard layout leave nothing at the cursor."""
from harness import *
from PIL import Image, ImageChops
# As the kernel numbers them. AltGr and ^ are a dead ~.
ALTGR, CIRCUMFLEX = 100, 13
KEYS = dict(esc=1, backspace=14, enter=28, x=45, n=49, space=57)
ENDS = dict(space='~', n='ñ', x='~x', esc='', backspace='')


def press_codes(*codes):
    for down, order in ((1, codes), (0, codes[::-1])):
        for c in order:
            js(f'global.ui.k.notify_key(imports.gi.GLib.get_monotonic_time()/1000,{c},{down});1')
            time.sleep(0.03)


def picture(name):
    w = main_win()
    time.sleep(0.15)
    shot(name)
    box = (w['x'] + 2, w['y'] + 78, w['x'] + w['w'] - 20, w['y'] + w['h'] - 5)
    return Image.open(f'{S}/{name}.png').convert('RGB').crop(box)


def differ(a, b):
    return ImageChops.difference(a, b).getbbox() is not None


def endings():
    typ('clear; read a\n')
    empty = picture('empty')
    typ('\n')
    for end, text in ENDS.items():
        # The same text without a dead key, for comparison.
        with open(f'{S}/text', 'w') as f:
            f.write(text)
        typ(f'clear; cat {S}/text; read a\n')
        expected = picture(f'{end}-expected')
        typ('\n')
        typ('clear; read a\n')
        press_codes(ALTGR, CIRCUMFLEX)
        check('a dead key shows', differ(empty, picture(f'{end}-dead')))
        press_codes(KEYS[end])
        check(f'~ and {end} leave {text!r}', not differ(expected, picture(f'{end}-after')))
        typ('\n')


def fast():
    # The harness cannot type > in this layout.
    typ(f'tee {S}/typed\n')
    for _ in range(5):
        press_codes(ALTGR, CIRCUMFLEX)
        press_codes(KEYS['n'])
    press_codes(KEYS['enter'])
    time.sleep(0.5)
    typed = open(S + '/typed').read()
    check('sequences right after each other', typed == 'ñ' * 5 + '\n', repr(typed))
    key('ctrl+c')


def swiss():
    gset('org.gnome.desktop.input-sources', 'sources', "[('xkb', 'ch')]")
    gset(prof(), 'cursor-blink-mode', 'off')


start(pre=swiss)
time.sleep(2)
launch('-w', '/usr')
run(endings, fast)
