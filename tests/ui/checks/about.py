"""The About dialog names this project and the original one."""
from harness import *

start()
launch()


def about():
    sp.run(['gapplication', 'action', ID, 'about'], check=True)
    wait(lambda: find('Credits'))
    time.sleep(0.8)
    shot('about')
    names = ' '.join(n['name'] for n in tree() if n['show'])
    check('it names both authors', 'Alex Bläuer' in names and 'Gerald Nunn' in names)
    check('it links to the repository', 'Tilix-rs on GitHub' in names)
    f = find('Credits', exact=True)[-1]
    dialog = [w for w in app() if w['focus']][0]
    click(*at(f, dialog))
    time.sleep(0.8)
    shot('credits')
    names = ' '.join(n['name'] for n in tree() if n['show'])
    check('the credits have the original application', 'Original application' in names and 'The Tilix contributors' in names)


run(about)
