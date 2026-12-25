"""A window that launches the command it is given with an activation token, on the key e."""
import gi, sys
gi.require_version('Gtk', '4.0')
from gi.repository import Gtk, Gdk, Gio

def act(a):
    w = Gtk.ApplicationWindow(application=a, default_width=500, default_height=300, title='launchapp')
    k = Gtk.EventControllerKey()

    def key(c, v, *r):
        x = Gdk.Display.get_default().get_app_launch_context()
        ch = chr(Gdk.keyval_to_unicode(v))
        if ch == 'e':
            Gio.AppInfo.create_from_commandline(sys.argv[1], 'Tilix-rs', Gio.AppInfoCreateFlags.SUPPORTS_STARTUP_NOTIFICATION).launch([], x)
        return True
    k.connect('key-pressed', key)
    w.add_controller(k)
    w.present()
a = Gtk.Application(application_id='x.y.launchapp')
a.connect('activate', act)
a.run([])
