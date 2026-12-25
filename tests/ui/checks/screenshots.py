"""Takes the screenshots for the README and the metainfo file, without names of people or computers.

tests/ui/run.sh wayland screenshots && cp target/ui-tests/wayland-screenshots/shot-*.png data/screenshots/
"""
import harness
from harness import *
if MODE != 'wayland':
    print('Only on Wayland')
    sys.exit()
with open(HOME + '/.bashrc', 'w') as f:
    f.write(r'''PS1='\[\e[1;34m\]\W\[\e[0m\] \$ '
alias ls='ls --color=always'
export GIT_PAGER=cat GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=color.ui GIT_CONFIG_VALUE_0=always
''')
os.makedirs(HOME + '/.config', exist_ok=True)
open(HOME + '/.hushlogin', 'w').close()
open(HOME + '/.sudo_as_admin_successful', 'w').close()
DEMO = HOME + '/weather'
IFACE = 'org.gnome.desktop.interface'


def window_shot(name):
    """Only the window in front, with its shadow on a transparent background"""
    move(5, 990)
    time.sleep(0.8)
    f = f'{S}/shot-{name}.png'
    harness.bus.call_sync('org.gnome.Shell', '/org/gnome/Shell/Screenshot', 'org.gnome.Shell.Screenshot', 'ScreenshotWindow',
                          GLib.Variant('(bbbs)', (True, False, False, f)), None, 0, 8000, None)
    p = GdkPixbuf.Pixbuf.new_from_file(f)
    check(f'{name}: at most 1600x900', p.get_width() <= 1600 and p.get_height() <= 900, f'{p.get_width()}x{p.get_height()}')


def git(*a, date='2026-01-05T10:00:00'):
    env = dict(os.environ, GIT_AUTHOR_DATE=date, GIT_COMMITTER_DATE=date, GIT_CONFIG_GLOBAL='/dev/null')
    sp.run(['git', '-C', DEMO, '-c', 'user.name=Demo', '-c', 'user.email=demo@example.org', *a], check=True, env=env, stdout=sp.DEVNULL)


def write(name, text):
    os.makedirs(os.path.dirname(f'{DEMO}/{name}'), exist_ok=True)
    open(f'{DEMO}/{name}', 'w').write(text)


def demo_project():
    write('README.md', '# Weather\n')
    git('init', '-q', '-b', 'main')
    code = 'fn main() {\n    let city = "Bern";\n    let celsius = 21.5;\n    println!("{city}: {celsius} °C");\n}\n'
    steps = (('Cargo.toml', '[package]\nname = "weather"\n', 'Start the project'), ('src/main.rs', code, 'Print the temperature'),
             ('src/forecast.rs', '', 'Add a forecast'), ('data/cities.json', '[]\n', 'Read the list of cities'),
             ('LICENSE', '', 'Add a license'), ('build.sh', '#!/bin/sh\ncargo build\n', 'Add a build script'))
    for name, text, message in steps:
        write(name, text)
        os.chmod(DEMO + '/build.sh', 0o755) if name == 'build.sh' else None
        git('add', '.')
        git('commit', '-q', '-m', message)
    write('src/main.rs', code.replace('"Bern"', '"Zurich"').replace('    println', '    let wind = 12;\n    println'))


def session(name, orientation, *commands):
    """A session file whose terminals run a command and then a shell"""
    panes = [{'type': 'Terminal', 'profile': UU, 'directory': DEMO, 'overrideCommand': f"bash -c '{c}; exec bash'"} for c in commands]
    data = {'version': '1.0', 'type': 'Session', 'name': name, 'width': 1200, 'height': 740, 'synchronizedInput': False,
            'child': {'type': 'Paned', 'orientation': orientation, 'position': 50, 'ratio': 0.5, 'child1': panes[0], 'child2': panes[1]}}
    f = f'{S}/{name}.json'
    json.dump(data, open(f, 'w'))
    return f


demo_project()
start(monitors=('1600x1000',))
gset(IFACE, 'color-scheme', 'prefer-dark')
launch('-w', DEMO, '--geometry=120x32')
key('ctrl+alt+r')
time.sleep(1)
typ('clear; git log --oneline\n')
key('ctrl+alt+d')
time.sleep(1)
typ('clear; ls -x . src\n')
key('alt+1')
time.sleep(0.5)
typ('clear; git diff\n')
time.sleep(1)
window_shot('tiling')

files = [session('Editor', 0, 'cat src/main.rs', 'git log --oneline'),
         session('Build', 1, 'git status --short', 'cat build.sh'),
         session('Website', 0, 'ls --color=always', 'git diff --color=always')]
launch(*[a for f in files for a in ('-s', f)])
time.sleep(1)
# The sidebar has pictures only of sessions that were shown.
for k in ('ctrl+pgup', 'ctrl+pgup', 'ctrl+pgdn', 'ctrl+pgdn'):
    key(k)
    time.sleep(0.8)
key('f12')
time.sleep(1.5)
window_shot('sessions')
key('esc')

gset(IFACE, 'color-scheme', 'default')
tilix('--preferences')
time.sleep(2.5)
w = [w for w in app() if w['title'].startswith('Preferences')][0]
press('Default', 'label', w, exact=True)
time.sleep(1)
press('Color', w=w, exact=True)
time.sleep(1)
window_shot('preferences')
sys.exit(1 if fails else 0)
