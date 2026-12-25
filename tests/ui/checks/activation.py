"""Another program launches the app, which has to bring its open window to the front.

Unlike in second_launch.py there is an activation token, which Wayland insists on.
"""
from harness import *

start()
launch()


def launched_by_program(command):
    launcher = program('launchapp', command)
    front('launchapp')
    before = focused()
    key('e')
    time.sleep(1.8)
    after = focused()
    launcher.terminate()
    time.sleep(0.6)
    return before == ['launchapp'], after


def modes():
    for mode in ('new-session', 'split-right', 'focus-window', 'new-window'):
        gset(SET, 'new-instance-mode', mode)
        started, after = launched_by_program(BIN)
        check(f'{mode} comes to the front', started and after[:1] == ['Tilix-rs: Terminal'], after)
    check('the token is not passed on to shells', sh('echo "[$XDG_ACTIVATION_TOKEN]"') == '[]')


def preferences():
    tilix('--preferences')
    time.sleep(2)
    started, after = launched_by_program(BIN + ' --preferences')
    check('--preferences comes to the front', started and after == ['Preferences: Global'], after)


run(modes, preferences)
