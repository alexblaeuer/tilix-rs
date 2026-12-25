"""Quake mode with a shortcut of the desktop. Two monitors only work on Wayland here."""
from harness import *

KEYS = 'org.gnome.settings-daemon.plugins.media-keys'
PATH = '/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/quake/'


def set_shortcut():
    gset(KEYS, 'custom-keybindings', f"['{PATH}']")
    binding = f'{KEYS}.custom-keybinding:{PATH}'
    gset(binding, 'name', 'Quake')
    gset(binding, 'command', BIN + ' --quake')
    gset(binding, 'binding', '<Super>F9')


def toggle():
    key('super+f9')
    time.sleep(1.2)


def shortcut():
    key('super+f9')
    wait(app, 8)
    time.sleep(1.5)
    check('the shortcut opens the window', bool(app()))
    check('it has the keyboard', sh('echo k') == 'k')
    toggle()
    check('the shortcut hides it', not app())
    toggle()
    check('and shows it again with the keyboard', bool(app()) and sh('echo k') == 'k')


def place():
    if MODE != 'x11':
        return
    area = js('(()=>{let r=Main.layoutManager.getWorkAreaForMonitor(0);return [r.x,r.y,r.width,r.height]})()')
    w = main_win()
    placed = (w['x'], w['y'], w['w']) == tuple(area[:3]) and abs(w['h'] - 0.4 * area[3]) < 4
    check('at the top with the full width and 40% of the height', placed, (area, w))
    check('on top and on all workspaces', w['above'] and w['sticky'])


def second_monitor():
    if MODE != 'wayland':
        return
    toggle()
    move(1800, 400)
    toggle()
    w = main_win()
    check('on the monitor with the pointer', w['mon'] == 1 and w['w'] == 1024, w)


start(monitors=('1280x800', '1024x768') if MODE == 'wayland' else ('1280x800',), pre=set_shortcut)
spawn(['/usr/libexec/gsd-media-keys'], 'media-keys.log')
time.sleep(2.5)
run(shortcut, place, second_monitor)
