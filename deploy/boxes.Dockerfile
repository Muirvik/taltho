# Image for `smidvi boxes`: the same server image plus the Docker command line.
# Only this service gets /var/run/docker.sock in the compose files.
# Build after deploy/image.sh smidvi:0.11.1:
#   docker build -f deploy/boxes.Dockerfile -t smidvi-boxes:0.11.1 deploy
ARG BASE=smidvi:0.11.1
FROM docker:29.1.3-cli AS dockercli
FROM ${BASE}
USER root
COPY --from=dockercli /usr/local/bin/docker /usr/local/bin/docker
RUN mkdir -p /boxes && chown -R node:node /boxes
HEALTHCHECK NONE
USER node
CMD ["smidvi", "boxes", "/etc/smidvi/boxes.toml"]
