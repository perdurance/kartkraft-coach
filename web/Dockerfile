# The build output is plain JavaScript, so it runs on the host's platform once and the
# result is copied into the runtime image of every target platform without emulation.
FROM --platform=$BUILDPLATFORM node:26-slim AS build
WORKDIR /src
ENV NEXT_TELEMETRY_DISABLED=1
RUN npm install --global pnpm@12.29.0
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY . .
RUN pnpm build \
    && cp -r .next/static .next/standalone/.next/static \
    && mkdir -p .next/standalone/.next/cache

FROM node:26-slim
WORKDIR /app
ENV NODE_ENV=production \
    NEXT_TELEMETRY_DISABLED=1 \
    PORT=3000 \
    RECORDER_URL=http://localhost:9105
COPY --from=build --chown=1000:1000 /src/.next/standalone ./
# Numeric, so that Kubernetes can check runAsNonRoot; uid 1000 is the image's `node` user.
USER 1000:1000
EXPOSE 3000
# Kubernetes sets HOSTNAME to the pod name, which would bind the server to the pod IP only.
CMD ["/usr/bin/env", "HOSTNAME=0.0.0.0", "node", "server.js"]
