"""Starts the desktop and the app of one check, and drives them. See run.sh."""
import os, sys, time, json, subprocess as sp, atexit, signal, traceback
import gi
from gi.repository import Gio, GLib
S = os.environ['S']
MODE = os.environ['MODE']
HOME = os.environ['HOME']
REPO = os.environ['REPO']
PROG = REPO + '/tests/ui/programs'
BIN = REPO + '/target/debug/tilix-rs'
ID = 'io.github.alexblaeuer.TilixRs'
SET = ID + '.Settings'
KB = ID + '.Keybindings'
PROF = ID + '.Profile:/io/github/alexblaeuer/TilixRs/profiles/%s/'
procs = []
# The virtual X11 display draws slowly.
_sl = time.sleep
if MODE == 'x11':
    time.sleep = lambda t: _sl(t * 1.8 if t >= 0.1 else t)

def spawn(a, log, **k):
    p = sp.Popen(a, stdout=open(f'{S}/{log}', 'ab'), stderr=sp.STDOUT, start_new_session=True, **k)
    procs.append(p)
    return p

def cleanup():
    for p in reversed(procs):
        try:
            os.killpg(p.pid, signal.SIGTERM)
        except OSError:
            pass
    time.sleep(0.3)
    for p in procs:
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except OSError:
            pass
atexit.register(cleanup)
signal.signal(signal.SIGTERM, lambda *a: sys.exit(9))

def gset(schema, key, val):
    sp.run(['gsettings', 'set', schema, key, val], check=True)

def gget(schema, key):
    return sp.run(['gsettings', 'get', schema, key], check=True, capture_output=True, text=True).stdout.strip()

def wait(f, t=8, what=''):
    e = time.time() + t
    while time.time() < e:
        try:
            r = f()
            if r:
                return r
        except Exception as x:
            r = x
        time.sleep(0.1)
    return None
bus = None

def js(code):
    r = bus.call_sync('org.gnome.Shell', '/org/gnome/Shell', 'org.gnome.Shell', 'Eval', GLib.Variant('(s)', (code,)), None, 0, 8000, None).unpack()
    if not r[0]:
        raise RuntimeError('js: ' + r[1])
    return json.loads(r[1]) if r[1] else None

def start(monitors=('1280x800',), app_args=None, pre=None):
    global bus
    iface = 'org.gnome.desktop.interface'
    gset(iface, 'enable-animations', 'false')
    gset(iface, 'cursor-blink', 'false')
    gset('org.gnome.desktop.screensaver', 'lock-enabled', 'false')
    gset('org.gnome.desktop.session', 'idle-delay', '0')
    gset('org.gnome.shell', 'welcome-dialog-last-shown-version', "'99'")
    gset(SET, 'tilix-import-offered', 'true')
    gset(SET, 'update-check-offered', 'true')
    gset(SET, 'warn-vte-config-issue', 'false')
    gset(PL, 'list', f"['{UU}']")
    gset(PL, 'default', f"'{UU}'")
    gset(PROF % UU, 'visible-name', 'Default')
    if pre:
        pre()
    os.environ['NO_AT_BRIDGE'] = '0'
    spawn(['/usr/libexec/at-spi-bus-launcher', '--launch-immediately'], 'atspi.log')
    if MODE == 'wayland':
        a = ['gnome-shell', '--headless', '--wayland', '--no-x11', '--unsafe-mode', '--wayland-display', 'ui-0']
        for m in monitors:
            a += ['--virtual-monitor', m]
        spawn(a, 'shell.log')
        os.environ.update(WAYLAND_DISPLAY='ui-0', GDK_BACKEND='wayland')
    else:
        r, w = os.pipe()
        p = sp.Popen(['Xvfb', '-displayfd', str(w), '-screen', '0', monitors[0] + 'x24', '+extension', 'RANDR', '+extension', 'GLX', '-nolisten', 'tcp'], pass_fds=[w], stdout=open(S + '/xvfb.log', 'wb'), stderr=sp.STDOUT, start_new_session=True)
        procs.append(p)
        os.close(w)
        d = os.read(r, 20).decode().strip()
        os.environ.update(DISPLAY=':' + d, GDK_BACKEND='x11')
        spawn(['gnome-shell', '--x11', '--unsafe-mode'], 'shell.log')
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    if not wait(lambda: js('Main.layoutManager._startingUp===false'), 25):
        print('SHELL DID NOT START')
        print(open(S + '/shell.log').read()[-1500:])
        sys.exit(3)
    js('global.ui={};const {Clutter:C2}=imports.gi;let s=C2.get_default_backend().get_default_seat();\nglobal.ui.p=s.create_virtual_device(C2.InputDeviceType.POINTER_DEVICE);global.ui.k=s.create_virtual_device(C2.InputDeviceType.KEYBOARD_DEVICE);Main.overview.hide();1')
    wait(lambda: js('!Main.overview.visible'))
    time.sleep(0.8)
    notes_clear()
    time.sleep(0.3)

def notes_clear():
    js('Main.messageTray.getSources().forEach(s=>s.notifications.slice().forEach(n=>n.destroy()));1')
SYM = dict(ctrl=65507, shift=65505, alt=65513, super=65515, esc=65307, enter=65293, tab=65289, bs=65288, up=65362, down=65364, left=65361, right=65363, pgup=65365, pgdn=65366, home=65360, end=65367, ins=65379, delete=65535, menu=65383, **{f'f{i}': 65469 + i for i in range(1, 13)})

def sym(k):
    return SYM.get(k) or (ord(k) if ord(k) < 256 else 16777216 + ord(k))

def _k(s, down):
    js(f'global.ui.k.notify_keyval(imports.gi.GLib.get_monotonic_time(),{s},{int(down)});1')

def key(combo):
    ks = [sym(k) for k in (combo.split('+') if len(combo) > 1 else [combo])]
    for k in ks:
        _k(k, 1)
        time.sleep(0.01)
    for k in reversed(ks):
        _k(k, 0)
        time.sleep(0.01)
    time.sleep(0.12)

def typ(t):
    for c in t:
        _k(sym('enter') if c == '\n' else ord(c), 1)
        _k(sym('enter') if c == '\n' else ord(c), 0)
        time.sleep(0.012)
    time.sleep(0.15)

def move(x, y, steps=1, frm=None):
    if frm:
        for i in range(1, steps + 1):
            move(frm[0] + (x - frm[0]) * i / steps, frm[1] + (y - frm[1]) * i / steps)
            time.sleep(0.025)
        return
    js(f'global.ui.p.notify_absolute_motion(imports.gi.GLib.get_monotonic_time(),{x},{y});1')

def btn(down, b=1):
    n = {1: 272, 2: 274, 3: 273}[b]
    js(f'global.ui.p.notify_button(imports.gi.GLib.get_monotonic_time(),{b},{int(down)});1')

def click(x, y, b=1, n=1):
    move(x, y)
    time.sleep(0.12)
    for _ in range(n):
        btn(1, b)
        time.sleep(0.03)
        btn(0, b)
        time.sleep(0.05)
    time.sleep(0.3)

def drag(a, b, mods=(), steps=15, hold=None, shot_at=None):
    move(*a)
    time.sleep(0.2)
    for m in mods:
        _k(sym(m), 1)
    time.sleep(0.2)
    btn(1)
    time.sleep(0.15)
    move(*b, steps=steps, frm=a)
    time.sleep(0.4)
    if shot_at:
        shot(shot_at)
    btn(0)
    for m in mods:
        _k(sym(m), 0)
    time.sleep(0.6)

def scroll(n, mods=()):
    for m in mods:
        _k(sym(m), 1)
    for _ in range(abs(n)):
        js(f'global.ui.p.notify_discrete_scroll(imports.gi.GLib.get_monotonic_time(),imports.gi.Clutter.ScrollDirection.{('DOWN' if n > 0 else 'UP')},0);1')
        time.sleep(0.04)
    for m in mods:
        _k(sym(m), 0)
    time.sleep(0.3)

def wins(cls=None):
    r = js('global.get_window_actors().map(a=>a.meta_window).map(w=>{let r=w.get_frame_rect(),b=w.get_buffer_rect();return {id:w.get_id(),title:w.get_title(),cls:w.get_wm_class(),x:r.x,y:r.y,w:r.width,h:r.height,bx:b.x,by:b.y,focus:w.has_focus(),max:w.get_maximized(),full:w.is_fullscreen(),min:w.minimized,above:w.is_above(),sticky:w.is_on_all_workspaces(),mon:w.get_monitor(),type:w.get_window_type(),deco:w.decorated}})')
    return [w for w in r if w['w'] > 0 and w['type'] in (0, 3, 4) and (not cls or cls.lower() in (w['cls'] or '').lower())]

def app():
    return wins('tilix')

def tilix(*a, bin=BIN, **k):
    n = len(app())
    p = spawn([bin, *a], 'app.log', **k)
    return p

def launch(*a, **k):
    n = len(app())
    p = tilix(*a, **k)
    w = wait(lambda: len(app()) > n and app(), 12)
    if not w:
        print('NO WINDOW')
        print(open(S + '/app.log').read()[-1500:])
        shot('nowindow')
    time.sleep(1.5)
    notes_clear()
    time.sleep(0.2)
    return p

def shot(n, cursor=False):
    f = f'{S}/{n}.png'
    if MODE == 'x11':
        _sl(0.5)
    bus.call_sync('org.gnome.Shell', '/org/gnome/Shell/Screenshot', 'org.gnome.Shell.Screenshot', 'Screenshot', GLib.Variant('(bbs)', (cursor, False, f)), None, 0, 8000, None)
    return f
gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf

def px(n, x, y):
    p = GdkPixbuf.Pixbuf.new_from_file(n if n.startswith('/') else f'{S}/{n}.png')
    o = int(y) * p.get_rowstride() + int(x) * p.get_n_channels()
    b = p.get_pixels()
    return tuple(b[o:o + 3])
fails = 0

def check(name, ok, info=''):
    global fails
    fails += not ok
    print(('PASS ' if ok else 'FAIL ') + name + (f'  [{info}]' if info != '' else ''))

def sh(cmd, out='o', t=6):
    """Types a command whose output goes to a file, returns the content"""
    f = f'{S}/{out}'
    if os.path.exists(f):
        os.unlink(f)
    typ(f'{cmd} > {f}.t; mv {f}.t {f}\n')
    return wait(lambda: os.path.exists(f) and [open(f).read()], t) and open(f).read().strip()

def section(f):
    try:
        f()
    except Exception:
        global fails
        fails += 1
        print('ERROR in', f.__name__)
        traceback.print_exc()

def tree(max=3000):
    gi.require_version('Atspi', '2.0')
    from gi.repository import Atspi
    d = Atspi.get_desktop(0)
    out = []

    def rec(o, dep):
        if o is None or len(out) > max:
            return
        try:
            c = o.get_component_iface()
            e = c.get_extents(Atspi.CoordType.WINDOW) if c else None
            st = o.get_state_set()
            out.append(dict(o=o, d=dep, role=o.get_role_name(), name=o.get_name(), e=(e.x, e.y, e.width, e.height) if e else None, show=st.contains(Atspi.StateType.SHOWING), focus=st.contains(Atspi.StateType.FOCUSED), sel=st.contains(Atspi.StateType.SELECTED), chk=st.contains(Atspi.StateType.CHECKED)))
            for i in range(o.get_child_count()):
                rec(o.get_child_at_index(i), dep + 1)
        except GLib.Error:
            pass
    for i in range(d.get_child_count()):
        a = d.get_child_at_index(i)
        if a and 'ilix' in (a.get_name() or ''):
            rec(a, 0)
    return out

def dump():
    for n in tree():
        if n['show'] and (n['name'] or n['focus']):
            print(' ' * n['d'], n['role'], repr(n['name'][:70]), n['e'], '*' if n['focus'] else '')

def find(name=None, role=None, exact=False):
    return [n for n in tree() if n['show'] and (name is None or (n['name'] == name if exact else name.lower() in n['name'].lower())) and (role is None or n['role'] == role)]
JW = "global.get_window_actors().map(a=>a.meta_window).filter(w=>(w.get_title()||'').startsWith('%s'))[0]"

def front(title):
    js(JW % title + '.activate(global.get_current_time());1')
    time.sleep(0.7)

def place(title, x, y):
    js(JW % title + f'.move_frame(true,{x},{y});1')
    time.sleep(0.5)

def program(name, *a):
    p = spawn(['python3', f'{PROG}/{name}.py', *a], name + '.log')
    wait(lambda: [w for w in wins() if w['title'] == name])
    time.sleep(1.2)
    return p

def focused():
    return [w['title'] for w in wins() if w['focus']]

def install():
    r = sp.run([REPO + '/install.sh', HOME + '/.local'], capture_output=True, text=True)
    check('install.sh', r.returncode == 0, r.stderr)
    os.environ['XDG_DATA_DIRS'] = HOME + '/.local/share:/usr/local/share:/usr/share'
    os.environ.pop('GSETTINGS_SCHEMA_DIR')

def share_environment():
    names = ('WAYLAND_DISPLAY', 'DISPLAY', 'GDK_BACKEND', 'GSETTINGS_BACKEND', 'XDG_DATA_DIRS')
    bus.call_sync('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'UpdateActivationEnvironment', GLib.Variant('(a{ss})', ({k: os.environ[k] for k in names if k in os.environ},)), None, 0, 3000, None)

def run(*checks):
    for f in checks:
        section(f)
    sys.exit(1 if fails else 0)

def main_win():
    a = [w for w in app() if w['type'] == 0]
    return a[-1] if a else None

def at(n, w=None):
    w = w or main_win()
    e = n['e']
    return (w['x'] + e[0] - 6 + e[2] / 2, w['y'] + e[1] + e[3] / 2)

def press(name, role=None, w=None, b=1, exact=False, i=0):
    f = find(name, role, exact)
    if not f:
        raise RuntimeError(f'no widget {name!r}')
    click(*at(f[i], w), b=b)
UU = '11111111-2222-3333-4444-555555555555'
PL = ID + '.SettingsList:/io/github/alexblaeuer/TilixRs/profiles/'

def prof():
    return PROF % UU

def cell(c, r, w=None, top=78):
    w = w or main_win()
    return (w['x'] + 1 + c * 10 + 5, w['y'] + top + 11 + 22 * r)

def col(n, w, x, y):
    return px(n, w['x'] + x, w['y'] + y)

def near(a, b, t=6):
    return all((abs(i - j) <= t for i, j in zip(a, b)))
