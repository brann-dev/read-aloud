#!/bin/bash
# Linux with PipeWire only. Runs the built app where nobody sees or hears it: a display of
# its own (cage, headless), its sound into a virtual device that writes what it is given to
# a file, its voices, settings and cache in a folder of its own, and a Music folder of its own
# for what it saves. "Listen on my phone" answers this computer only. Needs cage, grim, wtype,
# pactl.
#
#   npm run tauri build -- --no-bundle
#   scripts/dev/hidden-app.sh RUN start        RUN is a new, absolute folder for this run;
#                                              APP_ARGS="--check FILE" in front makes the
#                                              app try itself, and RUN/exit is how it ended
#   scripts/dev/hidden-app.sh RUN shot NAME    a picture of the window: RUN/NAME.png
#   scripts/dev/hidden-app.sh RUN keys ARGS... wtype ARGS, in that display only
#   scripts/dev/hidden-app.sh RUN route        where the app's sound goes; run it right after
#                                              pressing Play: it stops the app if the sound
#                                              is going anywhere but the test device
#   scripts/dev/hidden-app.sh RUN stop         RUN/played.raw is what was played
#                                              (16-bit mono, 24 kHz)
#
# An app that has replaced itself with a newer version and started again is no child of this
# run any more: `route` does not see it. Its sound still goes to the run's device, which
# `pactl list sink-inputs` shows.
#
# Why PIPEWIRE_NODE and not an ALSA settings file: a `pcm.!default` of type pipewire with
# a playback_node was ignored here, and the sound went to the real speakers.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
APP=${APP:-$HERE/../../target/release/read-aloud}
RUN=$1; ACTION=$2; shift 2

display() {
    local name; name=$(cat "$RUN/display" 2>/dev/null)
    if [ -z "$name" ] || [ "$name" = "${WAYLAND_DISPLAY:-}" ]; then echo "no hidden display" >&2; exit 1; fi
    echo "$name"
}

# The app's process and every process under it: an AppImage starts the program as a child.
family() {
    local todo=$1 all="" pid
    while [ -n "$todo" ]; do
        pid=${todo%% *}
        todo=${todo#"$pid"}; todo=${todo# }
        all="$all $pid"
        todo="$todo $(pgrep -P "$pid" | tr '\n' ' ')"; todo=${todo# }; todo=${todo% }
    done
    echo "$all"
}

case "$ACTION" in
start)
    mkdir -p "$RUN/data" "$RUN/config" "$RUN/cache" "$RUN/Music" "$RUN/Documents"
    # What a run before this one left here would be taken for this one's.
    rm -f "${RUN:?}/display" "${RUN:?}/app.pid" "${RUN:?}/exit"
    # Where the app saves MP3 files when nobody chooses a folder: not the person's own Music.
    printf 'XDG_MUSIC_DIR="%s/Music"\nXDG_DOCUMENTS_DIR="%s/Documents"\n' "$RUN" "$RUN" > "$RUN/config/user-dirs.dirs"
    # A device of this run's own: two runs at once would otherwise play into one file.
    SINK="readaloud_test_$$"
    echo "$SINK" > "$RUN/sink.name"
    MODULE=$(pactl load-module module-pipe-sink sink_name="$SINK" file="$RUN/sink.fifo" format=s16le rate=24000 channels=1) || exit 1
    echo "$MODULE" > "$RUN/module"
    cat "$RUN/sink.fifo" > "$RUN/played.raw" &
    echo $! > "$RUN/reader.pid"
    cat > "$RUN/inside.sh" <<INSIDE
#!/bin/bash
echo "\$WAYLAND_DISPLAY" > "$RUN/display"
echo \$\$ > "$RUN/app.pid"
# A keyboard that is there before the window is: without one the window is never told it
# has the keys, and what is typed later goes nowhere.
wtype -s 86400000 &
echo \$! > "$RUN/keyboard.pid"
sleep 0.3
"$APP" ${APP_ARGS:-}
echo \$? > "$RUN/exit"
INSIDE
    chmod +x "$RUN/inside.sh"
    env XDG_DATA_HOME="$RUN/data" XDG_CONFIG_HOME="$RUN/config" XDG_CACHE_HOME="$RUN/cache" \
        PIPEWIRE_NODE="$SINK" READALOUD_PHONES_LISTEN=127.0.0.1 \
        WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
        WEBKIT_DISABLE_DMABUF_RENDERER=1 GDK_BACKEND=wayland \
        cage -- "$RUN/inside.sh" > "$RUN/app.log" 2>&1 &
    echo $! > "$RUN/cage.pid"
    for wait in 1 2 3 4 5 6 7 8 9 10; do [ -s "$RUN/display" ] && break; sleep 0.3; done
    echo "display $(cat "$RUN/display" 2>/dev/null), app $(cat "$RUN/app.pid" 2>/dev/null)"
    ;;
shot)
    WAYLAND_DISPLAY=$(display) grim "$RUN/$1.png" && echo "$RUN/$1.png"
    ;;
keys)
    WAYLAND_DISPLAY=$(display) wtype "$@"
    ;;
route)
    SEEN=none
    SINK=$(cat "$RUN/sink.name") || exit 1
    for attempt in 1 2 3 4 5 6 7 8 9 10 11 12; do
        # shellcheck disable=SC2046  # one argument for each process
        SEEN=$(pw-dump | /usr/bin/python3 -I "$HERE/route.py" "$SINK" $(family "$(cat "$RUN/app.pid")"))
        case "$SEEN" in
            *"ANOTHER DEVICE"*) kill -TERM "$(cat "$RUN/cage.pid")"; echo "WRONG ROUTE, app stopped: $SEEN"; exit 1;;
            *"linked_to=['$SINK']"*) echo "route right: $SEEN"; exit 0;;
        esac
        sleep 0.1
    done
    echo "no stream seen: $SEEN"
    ;;
stop)
    kill -TERM "$(cat "$RUN/cage.pid")" 2>/dev/null
    kill -TERM "$(cat "$RUN/keyboard.pid")" 2>/dev/null
    sleep 0.5
    pactl unload-module "$(cat "$RUN/module")"
    sleep 0.3
    kill -TERM "$(cat "$RUN/reader.pid")" 2>/dev/null
    rm -f "${RUN:?}/sink.fifo"
    echo "stopped; $(stat -c %s "$RUN/played.raw" 2>/dev/null) bytes of sound written; test device left: $(pactl list short sinks | grep -c "$(cat "$RUN/sink.name")")"
    ;;
esac
