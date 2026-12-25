"""A window to have the focus, whose content can be dragged. Prints how drags end."""
import gi, sys
gi.require_version('Gtk', '4.0')
from gi.repository import Gtk, Gdk, GObject
kind = sys.argv[1]

def act(a):
    w = Gtk.ApplicationWindow(application=a, default_width=600, default_height=400, title='dragapp')
    if kind == 'vte':
        gi.require_version('Vte', '3.91')
        from gi.repository import Vte
        c = Vte.Terminal()
    else:
        c = Gtk.Label(label='x')
    s = Gtk.DragSource(actions=Gdk.DragAction.MOVE, propagation_phase=Gtk.PropagationPhase.CAPTURE)

    def prep(s, x, y):
        print('prepare state', int(s.get_current_event_state()), flush=True)
        return Gdk.ContentProvider.new_for_value('hi')
    s.connect('prepare', prep)
    s.connect('drag-begin', lambda *a: print('begin', flush=True))
    s.connect('drag-cancel', lambda s, d, r: print('cancel', r, flush=True))
    s.connect('drag-end', lambda *a: print('end', flush=True))
    c.add_controller(s)
    w.set_child(c)
    w.present()
a = Gtk.Application(application_id='x.y.dragapp')
a.connect('activate', act)
a.run([])
