# Image for shielded computers. Build after deploy/image.sh smidvi:0.11.1:
#   docker build -f deploy/box.Dockerfile -t smidvi-box:0.11.1 deploy
# It has the same brains and smidvi program, plus sudo for the user agent inside.
# The box never gets the Smidvi data folder or the Docker socket.
ARG BASE=smidvi:0.11.1
FROM ${BASE}
USER root
RUN (userdel -r node || true) && (groupdel node || true) && \
    n=0; until apt-get update && apt-get install -y --no-install-recommends sudo iptables ca-certificates; do n=$((n+1)); [ $n -lt 6 ] || exit 1; sleep 5; done && \
    rm -rf /var/lib/apt/lists/* && \
    useradd -m -u 1000 -s /bin/bash agent && \
    echo 'agent ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/agent && chmod 0440 /etc/sudoers.d/agent && \
    mkdir -p /home/agent/work/inbox && chown -R 1000:1000 /home/agent /data
ENV HOME=/home/agent
WORKDIR /home/agent/work
HEALTHCHECK NONE
USER agent
CMD ["/bin/sleep", "infinity"]
