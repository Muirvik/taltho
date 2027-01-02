# Smidvi met de AI-programma's erbij. Bouwen: deploy/image.sh NAAM
FROM node:22-bookworm-slim AS brains
RUN n=0; until apt-get update && apt-get install -y --no-install-recommends ca-certificates curl; do n=$((n+1)); [ $n -lt 6 ] || exit 1; sleep 5; done && rm -rf /var/lib/apt/lists/*
# Elk programma heeft een vaste versie en een controlegetal.
RUN set -eu; mkdir -p /brains/claude; curl -fsSL --retry 3 -o /tmp/a https://github.com/agentclientprotocol/claude-agent-acp/releases/download/v0.120.1/claude-agent-acp-linux-x64.tar.gz; \
  echo "2822464cf5d98510b2e46c8dee2586e0947236dc78f5e28d3cd47ea698a2327f  /tmp/a" | sha256sum -c -; tar -xzf /tmp/a -C /brains/claude; rm /tmp/a
RUN set -eu; mkdir /brains/antigravity; curl -fsSL --retry 3 -o /tmp/a https://storage.googleapis.com/antigravity-public/antigravity-cli/1.6.2-5702762789470208/linux-x64/cli_linux_x64.tar.gz; \
  echo "5d27b2b25f8a142815bf412d9a0bbde5e0cba4839f04616e6032f142b190736a  /tmp/a" | sha256sum -c -; tar -xzf /tmp/a -C /brains/antigravity; rm /tmp/a
RUN set -eu; mkdir /brains/opencode; curl -fsSL --retry 3 -o /tmp/a https://github.com/anomalyco/opencode/releases/download/v2.6.7/opencode-linux-x64.tar.gz; \
  echo "528ca8f31e1260ac12e3a1898227637fec5254fd0286f0b56dbe740b8ba87217  /tmp/a" | sha256sum -c -; tar -xzf /tmp/a -C /brains/opencode; rm /tmp/a

FROM node:22-bookworm-slim
RUN n=0; until apt-get update && apt-get install -y --no-install-recommends ca-certificates curl git openssh-client python3 ripgrep; do n=$((n+1)); [ $n -lt 6 ] || exit 1; sleep 5; done && rm -rf /var/lib/apt/lists/*
RUN npm install -g --no-audit --no-fund @agentclientprotocol/codex-acp@2.18.0 @qwen-code/qwen-code@0.33.1 && npm cache clean --force
COPY --from=brains /brains /opt/brains
RUN ln -s /opt/brains/claude/claude-agent-acp /opt/brains/antigravity/antigravity /opt/brains/opencode/opencode /opt/brains/claude/claude /usr/local/bin/ && ln -s /usr/local/lib/node_modules/@agentclientprotocol/codex-acp/node_modules/@openai/codex/bin/codex.js /usr/local/bin/codex && mkdir -p /data/run /etc/smidvi && chown -R node:node /data
COPY qwen-token-plan.json smidvi.toml boxes.toml smidvi-shielded.toml smidvi-full.toml /etc/smidvi/
COPY web /srv/web
COPY smidvi /usr/local/bin/smidvi
USER node
ENV HOME=/data/home
WORKDIR /data
EXPOSE 8790
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s CMD curl -fsS http://127.0.0.1:8790/health || exit 1
CMD ["smidvi", "serve", "/etc/smidvi/smidvi.toml"]
