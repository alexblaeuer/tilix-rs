"""Profile rules, and going from prompt to prompt."""
from harness import *
from PIL import Image

def pre():
    d = HOME + '/.local/share/applications'
    os.makedirs(d, exist_ok=True)
    t = open(f'{REPO}/data/{ID}.desktop').read()
    import re
    open(f'{d}/{ID}.desktop', 'w').write(re.sub('(?m)^Exec=tilix-rs', f'Exec={BIN}', t))
start(pre=pre)
launch('-w', '/usr')
P = prof()
w = main_win()
NOTE = 'Main.messageTray.getSources().flatMap(s=>s.notifications.map(n=>[s.title,n.title,n.body||n.bannerBodyText]))'

def rule():
    Q = '99999999-2222-3333-4444-555555555555'
    gset(PL, 'list', f"['{UU}','{Q}']")
    q = PROF % Q
    gset(q, 'visible-name', 'Etc')
    gset(q, 'use-theme-colors', 'false')
    gset(q, 'background-color', '#400000')
    gset(q, 'automatic-switch', "[':/etc']")
    time.sleep(0.6)
    typ('clear; PROMPT_COMMAND=\'printf "\\033]7;file://$HOSTNAME$PWD\\007"\'\n')
    time.sleep(0.5)
    shot('r0')
    typ('cd /etc\n')
    time.sleep(0.8)
    shot('r1')
    typ('cd /usr\n')
    time.sleep(0.8)
    shot('r2')
    c = [col(n, w, 700, 500) for n in ('r0', 'r1', 'r2')]
    check('profile rule comes and goes with the directory', c[1] == (64, 0, 0) and c[0] == c[2] != c[1], c)

def prompts():
    gset(KB, 'terminal-next-prompt', '<Ctrl><Alt>n')
    gset(KB, 'terminal-previous-prompt', '<Ctrl><Alt>p')
    typ("clear; PS1='\\[\\e]133;A\\a\\]\\u:\\$ \\[\\e]133;B\\a\\]'; PS0='\\e]133;C\\a'\n")
    time.sleep(0.4)
    for i in range(3):
        typ(f'echo P{i}; seq 60\n')
        time.sleep(0.4)
    s = []
    for k in ('', 'p', 'p', 'n', 'n'):
        if k:
            key('ctrl+alt+' + k)
            time.sleep(0.5)
        shot(f'p{len(s)}')
        # Without the scrollbar, which fades out.
        area = (w['x'] + 5, w['y'] + 85, w['x'] + 700, w['y'] + 590)
        s.append(hash(Image.open(f'{S}/p{len(s)}.png').crop(area).tobytes()))
    check('previous and next prompt move', len(set(s[:3])) == 3 and s[1] == s[3], s)
run(rule, prompts)
