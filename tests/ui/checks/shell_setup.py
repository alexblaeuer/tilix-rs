"""A shell reports its directory without any setup, and a message helps if it does not."""
from harness import *

TITLE = 'Shell Configuration'


def warn():
    gset(SET, 'warn-vte-config-issue', 'true')
    # What a new user of Ubuntu has.
    sp.run(['cp', '/etc/skel/.bashrc', HOME], check=True)


start(pre=warn)


def warning():
    return [w for w in wins() if w['title'] == TITLE]


def without_setup():
    p = launch()
    time.sleep(3)
    check('no message with the files of a new user', not warning())
    typ('cd /usr/share\n')
    key('ctrl+alt+r')
    time.sleep(1.5)
    check('a split opens in the current directory', sh('pwd') == '/usr/share')
    check('the shell is not a login shell', sh('shopt login_shell').endswith('off'))
    shot('split')
    p.terminate()
    p.wait()
    time.sleep(1)


def replaced():
    with open(HOME + '/.bashrc', 'a') as f:
        f.write('\nPROMPT_COMMAND=true\n')
    launch()
    check('a message if .bashrc replaces the command', wait(warning))
    time.sleep(0.8)
    shot('message')
    names = ' '.join(n['name'] for n in tree() if n['show'])
    check('it has the lines for .bashrc', '~/.bashrc' in names and '/etc/profile.d/vte' in names)
    check('it mentions the login shell', 'login shell' in names)
    key('esc')
    time.sleep(0.5)
    check('Escape closes it', not warning())


run(without_setup, replaced)
