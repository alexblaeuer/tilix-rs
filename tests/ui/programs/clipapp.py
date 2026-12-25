"""A window with a text field, and with files and a text to drag from."""
import gi, sys, os
gi.require_version('Gtk', '4.0')
from gi.repository import Gtk, Gdk, GObject, Gio
S = os.environ['S']

def act(a):
    w = Gtk.ApplicationWindow(application=a, default_width=420, default_height=300, title='clipapp')
    b = Gtk.Box(orientation=1)
    t = Gtk.TextView(vexpand=True)
    b.append(t)
    t.get_buffer().connect('changed', lambda f: open(S + '/clip', 'w').write(f.get_property('text')))
    for name, val in (('files', Gdk.FileList.new_from_list([Gio.File.new_for_path('/tmp/a b.txt'), Gio.File.new_for_path('/tmp/c')])), ('text', 'dropped text')):
        l = Gtk.Label(label=name, height_request=50)
        s = Gtk.DragSource(actions=Gdk.DragAction.COPY)
        s.connect('prepare', lambda s, x, y, v=val: Gdk.ContentProvider.new_for_value(v))
        l.add_controller(s)
        b.append(l)
    w.set_child(b)
    w.present()
    t.grab_focus()
a = Gtk.Application(application_id='x.y.clipapp')
a.connect('activate', act)
a.run([])
