# Hosting a sixm server

A sixm server is one program, `sixm-server.exe`. It needs no game, no GPU
and no account: a spare PC or a small Windows VPS will do. Players join it
from their game with sixm.

## 1. Set it up

Unzip the sixm-server package into a folder of its own:

```
sixm-server/
  sixm-server.exe
  server.toml       # the settings
  admins.txt        # who may run admin commands
  start.bat         # starts the server in a window
  resources/        # what makes your server's game
    chat/
    README.md       # how to write your own resources
  HOSTING.md        # this file
```

Only have the program? Run `sixm-server init` in its folder: it writes
`server.toml`, `admins.txt` and `resources/` (with the chat), and leaves
alone any that are already there.

Open `server.toml` and look it over: the name, the player limit, the time of
day and weather. A setting can also be given as a flag
(`sixm-server --max-players 10`), and a flag wins over the file;
`sixm-server --help` lists them.

## 2. Start it

Double-click `start.bat` (or run `sixm-server` in a terminal in that
folder). It prints the port, the certificate's fingerprint and the resources
it started:

```
sixm-server on 0.0.0.0:30120 (UDP/QUIC); certificate sha256 9b61...
chat 1.0 started: 1 server, 1 client scripts
```

Windows may ask whether to let it through the firewall: allow it on private
networks (and public ones, if players will come from the internet).

The window is the server's **console**: type `help` there. Close the window
or press Ctrl+C to stop it.

The first start makes `sixm-server.key` and `sixm-server.cert`: the
server's identity. Keep them (back them up): players' games and the list
know your server by them. Don't share them.

## 3. Let players reach it

The server listens on **UDP port 30120** (`bind` in `server.toml`).

- **Same network (LAN):** players connect to this PC's local address. Nothing
  else to do.
- **Internet, port forwarding:** on your router, forward UDP 30120 to this
  PC. Players connect to your public address.
- **Internet, no port forwarding** (a router you don't control, CGNAT): use a
  UDP tunnel service, such as playit.gg. Make a UDP tunnel to
  `127.0.0.1:30120`; it gives you an address like `something.at.ply.gg:12345`.
  Put that in `server.toml` as `public` under `[list]`, so the list gives
  players the tunnel's address and not yours.

## 4. Put it on the server list (optional)

In `server.toml`:

```toml
[list]
enabled = true
name = "Beach Hangout"
description = "Chill free roam, EU"
tags = ["eu", "chill"]
story = true      # listed twice: "(free roam)" and "(story mode)"
# public = "something.at.ply.gg:12345"   # with a tunnel
```

Restart the server. It shows `listed: ...` once the list has it, or `not
listed:` and why. It stays listed while it runs (a heartbeat every 30 s) and
leaves the list when it stops. The list is at
<https://sixm-servers.vercel.app>.

## 5. How players join

In the game, with sixm loaded, from the F8 console:
- `servers`, then `join 3`: a server from the list;
- `connect 1.2.3.4` or `connect something.at.ply.gg:12345`: one by address.

From the website: the **Join** button opens the game, once a player has run
`sixm-server links install` once.

### Optional first-join setup

Use a server and client that support first-join onboarding. Set
\`first_join = true\` at the top level of \`server.toml\` (before \`[list]\`), or
pass \`--first-join\` to the server. It is off by default. Listed servers
advertise the setup in both Free Roam and Story Mode. Updated clients show
the welcome card and starter commands in the F7 browser. Players who join
directly can set a name with \`name <name>\` in F8 and reconnect if refused.

Names are checked on the server, case-insensitively across both modes.
A name stays claimed by the player's verified installation identity after
they leave. Successfully joining with a different valid, available name
releases their old name. Players still using a default name must pick one
before joining, so announce that change before enabling this on a public
server.

Back up the registry next to the server identity files (normally
\`sixm-server.character-names.json\`). It's server-only data; don't publish
or share it. A missing registry starts empty. An unreadable or corrupt
existing registry stops startup, and failed writes refuse the join rather
than silently losing a claim. Test with a separate local server folder
before enabling this on your live server.

## 6. Admins

An admin may run the restricted commands (such as `/say`, or any your
resources make restricted). With the player in the server, type into the
console:

```
players               # who is in: #1 alice, #2 bob ...
admin add alice       # or: admin add #1
admin                 # the admins, and who of them is in
admin remove alice
```

`admin add` saves the player's key in `admins.txt`, so they stay an admin
across restarts and name changes. The console itself can always run
everything.

## 7. The console

| | |
|---|---|
| `players` | who is in |
| `admin`, `admin add <player>`, `admin remove <player>` | admins |
| `time 18:30`, `weather rain`, `weather none`, `ambient on\|off`, `world` | the world |
| `objects`, `remove <id>` | the shared cars and objects |
| `resources` | the resources and whether they run |
| `start <name>`, `stop <name>`, `restart <name>`, `refresh` | run them; `restart` after editing one sends players the new version at once; `refresh` looks for new folders |
| anything else | a resource's command, as the console: `say hello` (the chat's) |

## 8. Your own resources

A resource is a folder in `resources/`: a small `resource.toml` and Luau
scripts. Server scripts run on the server; client scripts are sent to every
player who joins and run in their game. Chat is one, and the place to start
from: copy `resources/chat` to `resources/mychat` and change it. Then in the
console: `stop chat`, `refresh`, `start mychat` (two chats would both
answer `/me`). Set `autostart = false` in the old one's `resource.toml`, or
delete its folder, so it doesn't start again with the server.

`resources/README.md` describes everything scripts can do. Scripts run in a
sandbox (no files, no network, time and memory limits), so a server's
resources can't harm its players' PCs.

## 9. Versions

A server and the games joining it must run the same sixm protocol. A game of
another version is refused with the reason: "your sixm is older ... update
sixm", or "this server runs an older sixm ... it needs updating". The list
shows a server of another version as such.

To update: stop the server, replace `sixm-server.exe` with the new one, and
start it again. Keep `server.toml`, `admins.txt`, the key and certificate,
and your own resources. Look at the new package's `resources/chat` for
changes to the chat, if you changed your copy.

## On Linux

The same server runs on Linux (x86-64). Use the Linux package,
`sixm-server-linux-x86_64-p<N>.tar.gz`: unpack it, look over
`server.toml`, then `./start.sh`. Everything above holds, with
`sixm-server` for `sixm-server.exe`; open the UDP port in the firewall
(`sudo ufw allow 30120/udp`, for one). `docker stop`, `systemctl stop` and
Ctrl+C all stop it cleanly, taking it off the list.

**Several servers on one machine:** a folder each, each with its own `bind`
port in `server.toml` (30120, 30121, ...) and its own key and certificate.

**systemd:** `deploy/systemd/sixm-server@.service` (in the source) runs one
server per folder under `/srv/sixm`: `systemctl enable --now
sixm-server@one`. Its comments have the steps.

**Docker:** the repository's `Dockerfile` builds an image whose `/data` is
the server's folder (filled with the defaults on the first start):

```
docker build -t sixm-server .
docker run -d --name sixm1 -p 30120:30120/udp -v sixm1:/data sixm-server
docker run -d --name sixm2 -p 30121:30120/udp -v sixm2:/data sixm-server
```

Each container keeps its port 30120 inside; the host port is what players
use. Settings go in `/data/server.toml` or as flags after the image's name.

**Build it yourself:** `cargo build --release -p sixm-server`, then
`apps/sixm-server/package.sh` makes the package in `dist/`.

**Tunnels:** players reach the server over UDP (QUIC). A tunnel must carry
UDP from anyone on the internet: Cloudflare Tunnel's public hostnames carry
HTTP only, so they won't do; forward the port, or use a UDP tunnel
(playit.gg) or a relay on a machine with a public address.

## Troubleshooting

- **No one can join over the internet:** check the forwarded port is UDP
  (not TCP), and the firewall lets `sixm-server.exe` through. A tunnel's
  address must be in `public`.
- **`not listed:`** the reason follows. The list only takes servers whose
  heartbeats it can trust (signed by the key).
- **A resource didn't start:** the console says why (a script error, with its
  line). Fix it and `restart <name>`.
- **A misspelt setting:** the server refuses to start and names it.
