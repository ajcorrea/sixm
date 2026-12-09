# sixm-server for Linux, in a container.
#
#   docker build -t sixm-server .
#   docker run -d --name sixm1 -p 30120:30120/udp -v sixm1:/data sixm-server
#
# /data is the server's folder: server.toml, admins.txt, resources/ and its
# key and certificate. On the first start it is filled with the defaults
# (`sixm-server init`); after that what is there is kept. Keep the volume:
# the key and certificate are the server's identity.

FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
# rust-toolchain.toml names the toolchain; rustup fetches it.
RUN cargo build --release --locked -p sixm-server \
 && cp target/release/sixm-server /sixm-server \
 && mkdir /defaults && cd /defaults && /sixm-server init >/dev/null \
 && for r in stats peds save bug traffic; do \
      if [ -d /src/apps/sixm-server/resources/$r ]; then \
        cp -r /src/apps/sixm-server/resources/$r resources/ && rm -f resources/$r/store.json; \
      fi; \
    done

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --home /data --uid 10001 sixm \
 && mkdir /data && chown sixm /data
COPY --from=build /sixm-server /usr/local/bin/sixm-server
COPY --from=build /defaults /opt/sixm/defaults
COPY deploy/docker-entrypoint.sh /usr/local/bin/docker-entrypoint.sh
USER sixm
WORKDIR /data
VOLUME /data
EXPOSE 30120/udp
ENTRYPOINT ["docker-entrypoint.sh"]
