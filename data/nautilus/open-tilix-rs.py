# -*- coding: UTF-8 -*-
# Menu entries in Nautilus that open Tilix-rs in a folder.
# Ported from the extension of Tilix, which is based on an example by Martin Enlund.
#
# Needs nautilus-python. Goes to /usr/share/nautilus-python/extensions or to
# ~/.local/share/nautilus-python/extensions; restart Nautilus with "nautilus -q".

import shlex
import shutil
from subprocess import Popen
from urllib.parse import unquote, urlparse

from gi.repository import Gio, GObject, Nautilus

REMOTE_URI_SCHEMES = ("ftp", "sftp")


def remote_command(uri, is_directory):
    """The ssh call for a location, as a list of arguments.

    The remote shell reads its last argument as code, so the path is quoted.
    """
    location = urlparse(uri)
    host = location.hostname or ""
    if location.username:
        host = "{}@{}".format(unquote(location.username), host)
    command = ["ssh", "-t"]
    if location.port and location.scheme == "sftp":
        command += ["-p", str(location.port)]
    # Whatever follows is not an option.
    command += ["--", host]
    if is_directory:
        path = shlex.quote(unquote(location.path) or "/")
        command.append("cd {} ; exec $SHELL".format(path))
    return command


def open_terminal(file_):
    terminal = shutil.which("tilix-rs")
    if not terminal:
        return
    if file_.get_uri_scheme() in REMOTE_URI_SCHEMES:
        command = remote_command(file_.get_uri(), file_.is_directory())
        Popen([terminal, "-e"] + command)
        return
    path = Gio.File.new_for_uri(file_.get_uri()).get_path()
    Popen([terminal, "-w", path] if path else [terminal])


class OpenTilixRsExtension(GObject.GObject, Nautilus.MenuProvider):
    def _item(self, name, label, tip, file_):
        item = Nautilus.MenuItem(name="TilixRs::" + name, label=label, tip=tip)
        item.connect("activate", lambda _item: open_terminal(file_))
        return item

    # Nautilus before version 43 passes the window as the first argument.
    def get_file_items(self, *args):
        files = args[-1]
        if len(files) != 1 or not files[0].is_directory():
            return []
        file_ = files[0]
        if file_.get_uri_scheme() in REMOTE_URI_SCHEMES:
            tip = "Open Remote Tilix-rs In {}".format(file_.get_uri())
            return [self._item("open_remote", "Open Remote Tilix-rs", tip, file_)]
        tip = "Open Tilix-rs In {}".format(file_.get_name())
        return [self._item("open", "Open In Tilix-rs", tip, file_)]

    def get_background_items(self, *args):
        file_ = args[-1]
        if file_.get_uri_scheme() in REMOTE_URI_SCHEMES:
            tip = "Open Remote Tilix-rs In This Directory"
            return [self._item("open_remote_here", "Open Remote Tilix-rs Here", tip, file_)]
        tip = "Open Tilix-rs In This Directory"
        return [self._item("open_here", "Open Tilix-rs Here", tip, file_)]
