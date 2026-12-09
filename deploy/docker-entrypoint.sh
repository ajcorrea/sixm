#!/bin/sh
# Fills an empty /data with the default settings and resources, then runs the
# server there. Arguments are passed on (`docker run ... sixm-server --name X`).
set -e
if [ ! -e /data/server.toml ]; then
    cp -r /opt/sixm/defaults/. /data/
fi
exec sixm-server "$@"
