"""Installs the release build into the home of the check, starts it and removes it."""
from harness import *

APP = f"imports.gi.Shell.AppSystem.get_default().lookup_app('{ID}.desktop')"
KEYFILE = HOME + '/.config/glib-2.0/settings/keyfile'


def overview():
    js('Main.overview.show();1')
    time.sleep(1.5)
    typ('tilix-rs')
    time.sleep(1.5)
    shot('overview')
    key('enter')
    wait(app, 10)
    time.sleep(1.5)
    windows = app()
    check('starts from the overview', len(windows) == 1 and windows[0]['focus'])
    check('and has the keyboard', sh('echo k') == 'k')


def entries():
    for entry in ('new-window', 'new-session', 'preferences'):
        js(APP + f".launch_action('{entry}',0,-1);1")
        time.sleep(2)
        titles = [w['title'] for w in app()]
        if entry == 'new-session':
            check(entry, len(titles) == 2 and any(n['name'] == '2 / 2' for n in tree()), titles)
        else:
            check(entry, len(titles) == (2 if entry == 'new-window' else 3), titles)


def manual():
    env = {**os.environ, 'MANPATH': HOME + '/.local/share/man'}
    page = sp.run(['man', '-P', 'cat', 'tilix-rs'], capture_output=True, text=True, env=env)
    check('man page', page.returncode == 0 and 'SYNOPSIS' in page.stdout, page.stderr)


def uninstall():
    gset(SET, 'sidebar-on-right', 'true')
    before = open(KEYFILE).read()
    result = sp.run([REPO + '/uninstall.sh', HOME + '/.local'], capture_output=True, text=True)
    files = sp.run(['find', HOME + '/.local', '-type', 'f'], capture_output=True, text=True).stdout
    left = [f for f in files.split() if 'ilix' in f.removeprefix(HOME)]
    check('uninstall.sh removes everything', result.returncode == 0 and not left, left)
    check('and keeps the settings', open(KEYFILE).read() == before)


install()
start()
share_environment()
run(overview, entries, manual, uninstall)
