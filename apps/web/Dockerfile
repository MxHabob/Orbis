# syntax=docker/dockerfile:1.7

FROM oven/bun:1-alpine AS builder
WORKDIR /workspace

COPY package.json bun.lock tsconfig.json ./
COPY apps/web/package.json apps/web/package.json
COPY packages/ packages/

RUN bun install --frozen-lockfile --ignore-scripts

COPY apps/web/ apps/web/

ENV NODE_ENV=production \
    VITE_API_URL=same-origin

RUN bun run --cwd apps/web build

FROM caddy:2-alpine AS runtime

ENV ORBIS_API_UPSTREAM=orbis-api:3000 \
    CADDY_ADMIN=off

COPY --from=builder /workspace/apps/web/build /srv
COPY apps/web/Caddyfile /etc/caddy/Caddyfile

EXPOSE 80

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD wget -q -O /dev/null http://127.0.0.1:80/index.html || exit 1
