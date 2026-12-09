#!/usr/bin/env bash
# Makes the Linux server package from the release build
# (cargo build --release -p sixm-server first):
# dist/sixm-server-linux-x86_64-p<protocol>.tar.gz.
#
#   apps/sixm-server/package.sh
#
# The archive holds sixm-server, what `sixm-server init` writes (server.toml,
# admins.txt, resources/ with the chat and its README), the other default
# resources, HOSTING.md and start.sh. No key or certificate: each server makes
# its own at first start.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
exe="$target/release/sixm-server"
[ -x "$exe" ] || { echo "no $exe: build it first (cargo build --release -p sixm-server)" >&2; exit 1; }

proto="$(sed -n 's/^pub const VERSION: u32 = \([0-9]*\);.*/\1/p' "$root/crates/larp-net/src/proto.rs" | head -n1)"
[ -n "$proto" ] || { echo "no protocol version in proto.rs" >&2; exit 1; }

name="sixm-server-linux-$(uname -m)-p$proto"
dist="$root/dist"
stage="$dist/$name"
rm -rf "$stage"
mkdir -p "$stage"

cp "$exe" "$stage/"
(cd "$stage" && ./sixm-server init >/dev/null)
cp "$here/HOSTING.md" "$stage/"
# The resources `init` does not write.
for r in stats peds save bug traffic; do
    if [ -d "$here/resources/$r" ]; then
        cp -r "$here/resources/$r" "$stage/resources/"
        rm -f "$stage/resources/$r/store.json"
    fi
done

cat > "$stage/start.sh" <<'SH'
#!/usr/bin/env bash
# Starts the sixm server with server.toml's settings. Ctrl+C stops it.
cd "$(dirname "$0")"
exec ./sixm-server "$@"
SH
chmod +x "$stage/start.sh" "$stage/sixm-server"

for must in sixm-server server.toml admins.txt start.sh HOSTING.md resources/chat/resource.toml resources/README.md; do
    [ -e "$stage/$must" ] || { echo "the package lacks $must" >&2; exit 1; }
done
if find "$stage" -name '*.key' -o -name '*.cert' | grep -q .; then
    echo "the package holds a key or certificate" >&2; exit 1
fi

tar -C "$dist" -czf "$dist/$name.tar.gz" "$name"
echo "$dist/$name.tar.gz"
