# Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
# Bridge between the player and the media keys of the desktop (MPRIS over D-Bus).
#
# Started by the player as  python3 -c <this text>. The player writes one line of JSON to the standard
# input whenever its state changes; this script shows that state on the session bus, where the desktop
# (media keys, the media applet, a headset button, KDE Connect) finds it. What the desktop asks for comes
# back to the player as one word per line on the standard output. When the player goes away the input
# closes and the script ends with it.
import json
import sys
import threading
import time

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

NAME = "org.mpris.MediaPlayer2.cassetteretroplayer"
PATH = "/org/mpris/MediaPlayer2"
ROOT = "org.mpris.MediaPlayer2"
PLAYER = "org.mpris.MediaPlayer2.Player"

XML = """
<node>
  <interface name="org.mpris.MediaPlayer2">
    <method name="Raise"/>
    <method name="Quit"/>
    <property name="CanQuit" type="b" access="read"/>
    <property name="CanRaise" type="b" access="read"/>
    <property name="HasTrackList" type="b" access="read"/>
    <property name="Identity" type="s" access="read"/>
    <property name="DesktopEntry" type="s" access="read"/>
    <property name="SupportedUriSchemes" type="as" access="read"/>
    <property name="SupportedMimeTypes" type="as" access="read"/>
  </interface>
  <interface name="org.mpris.MediaPlayer2.Player">
    <method name="Next"/>
    <method name="Previous"/>
    <method name="Pause"/>
    <method name="PlayPause"/>
    <method name="Stop"/>
    <method name="Play"/>
    <method name="Seek"><arg name="Offset" type="x" direction="in"/></method>
    <method name="SetPosition"><arg name="TrackId" type="o" direction="in"/><arg name="Position" type="x" direction="in"/></method>
    <method name="OpenUri"><arg name="Uri" type="s" direction="in"/></method>
    <signal name="Seeked"><arg name="Position" type="x"/></signal>
    <property name="PlaybackStatus" type="s" access="read"/>
    <property name="LoopStatus" type="s" access="read"/>
    <property name="Rate" type="d" access="read"/>
    <property name="Shuffle" type="b" access="read"/>
    <property name="Metadata" type="a{sv}" access="read"/>
    <property name="Volume" type="d" access="read"/>
    <property name="Position" type="x" access="read"/>
    <property name="MinimumRate" type="d" access="read"/>
    <property name="MaximumRate" type="d" access="read"/>
    <property name="CanGoNext" type="b" access="read"/>
    <property name="CanGoPrevious" type="b" access="read"/>
    <property name="CanPlay" type="b" access="read"/>
    <property name="CanPause" type="b" access="read"/>
    <property name="CanSeek" type="b" access="read"/>
    <property name="CanControl" type="b" access="read"/>
  </interface>
</node>
"""

state = {"status": "Stopped", "loaded": False, "title": "", "artist": "", "album": "", "length": 0, "position": 0, "track": 0, "loop": "None"}
stamp = time.monotonic()
loop = GLib.MainLoop()
connection = None


def say(word):
    sys.stdout.write(word + "\n")
    sys.stdout.flush()


def position():
    value = int(state["position"])
    if state["status"] == "Playing":
        value += int((time.monotonic() - stamp) * 1e6)
    if state["length"] > 0:
        value = min(value, int(state["length"]))
    return max(0, value)


def metadata():
    if not state["loaded"]:
        return GLib.Variant("a{sv}", {"mpris:trackid": GLib.Variant("o", "/org/mpris/MediaPlayer2/TrackList/NoTrack")})
    data = {"mpris:trackid": GLib.Variant("o", "/iamd/cassetteplayer/track/%d" % int(state["track"])),
            "xesam:title": GLib.Variant("s", state["title"])}
    if state["length"] > 0:
        data["mpris:length"] = GLib.Variant("x", int(state["length"]))
    if state["artist"]:
        data["xesam:artist"] = GLib.Variant("as", [state["artist"]])
    if state["album"]:
        data["xesam:album"] = GLib.Variant("s", state["album"])
    return GLib.Variant("a{sv}", data)


def player_property(name):
    loaded = bool(state["loaded"])
    if name == "PlaybackStatus":
        return GLib.Variant("s", state["status"])
    if name == "LoopStatus":
        return GLib.Variant("s", state["loop"])
    if name == "Metadata":
        return metadata()
    if name == "Position":
        return GLib.Variant("x", position())
    if name in ("Rate", "MinimumRate", "MaximumRate", "Volume"):
        return GLib.Variant("d", 1.0)
    if name == "Shuffle":
        return GLib.Variant("b", False)
    if name in ("CanGoNext", "CanGoPrevious", "CanPlay", "CanPause"):
        return GLib.Variant("b", loaded)
    if name == "CanSeek":
        return GLib.Variant("b", False)
    if name == "CanControl":
        return GLib.Variant("b", True)
    return None


def root_property(name):
    if name == "Identity":
        return GLib.Variant("s", "Cassette Retro Player")
    if name == "DesktopEntry":
        return GLib.Variant("s", "cassette-retro-player")
    if name in ("SupportedUriSchemes", "SupportedMimeTypes"):
        return GLib.Variant("as", [])
    if name == "CanRaise":
        return GLib.Variant("b", True)
    if name in ("CanQuit", "HasTrackList"):
        return GLib.Variant("b", False)
    return None


def on_get(conn, sender, path, interface, name):
    return player_property(name) if interface == PLAYER else root_property(name)


WORDS = {"Next": "next", "Previous": "previous", "Pause": "pause", "PlayPause": "playpause", "Stop": "stop", "Play": "play", "Raise": "raise"}


def on_call(conn, sender, path, interface, method, parameters, invocation):
    word = WORDS.get(method)
    if word:
        say(word)
    # Seek, SetPosition, OpenUri and Quit are accepted and ignored: a tape is wound, not jumped
    invocation.return_value(None)


def apply(new):
    global stamp
    changed = {}
    before_status, before_meta, before_loaded, before_loop = state["status"], metadata(), state["loaded"], state["loop"]
    for key in state:
        if key in new:
            state[key] = new[key]
    stamp = time.monotonic()
    if state["status"] != before_status:
        changed["PlaybackStatus"] = GLib.Variant("s", state["status"])
    if state["loop"] != before_loop:
        changed["LoopStatus"] = GLib.Variant("s", state["loop"])
    if not metadata().equal(before_meta):
        changed["Metadata"] = metadata()
    if state["loaded"] != before_loaded:
        for name in ("CanGoNext", "CanGoPrevious", "CanPlay", "CanPause"):
            changed[name] = GLib.Variant("b", bool(state["loaded"]))
    if changed and connection is not None:
        connection.emit_signal(None, PATH, "org.freedesktop.DBus.Properties", "PropertiesChanged",
                               GLib.Variant("(sa{sv}as)", (PLAYER, changed, [])))
    return False


def read_input():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            GLib.idle_add(apply, json.loads(line))
        except ValueError:
            pass
    GLib.idle_add(loop.quit)


def on_bus(conn, name):
    global connection
    connection = conn
    node = Gio.DBusNodeInfo.new_for_xml(XML)
    for interface in node.interfaces:
        conn.register_object(PATH, interface, on_call, on_get, None)


def on_name(conn, name):
    say("ready")


def on_lost(conn, name):
    # No session bus, or another player window already has the name
    say("unavailable")
    loop.quit()


Gio.bus_own_name(Gio.BusType.SESSION, NAME, Gio.BusNameOwnerFlags.DO_NOT_QUEUE, on_bus, on_name, on_lost)
threading.Thread(target=read_input, daemon=True).start()
loop.run()
