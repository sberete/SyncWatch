# Deploying SyncWatch on a server

The runbook for the day the site goes online: one small VPS, one domain, the
whole stack in Docker, HTTPS from Caddy. Every command is meant to be run from
the repository root on the server unless it says otherwise.

The target we prepared for: an OVH VPS-1 (2 vCores, 4 GB RAM, 40 GB NVMe,
~4,57 € TTC/month), a domain pointed at it, Ubuntu 24.04.

## 0. Before touching the server

- **DNS**: one `A` record for the domain (and `www`, optional) pointing at the
  VPS's public IPv4. Wait for it to resolve (`dig +short your-domain`) before
  starting Caddy, otherwise Let's Encrypt fails and backs off.
- **Firewall at OVH**: 22, 80 and 443 open. Nothing else needs to be public.

## 1. Server bootstrap

```bash
# as root, once
adduser --disabled-password --gecos "" syncwatch
usermod -aG sudo syncwatch
apt update && apt upgrade -y
apt install -y ufw git make

# Docker + the compose plugin, from Docker's own repository
install -m 0755 -d /etc/apt/keyrings
curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
chmod a+r /etc/apt/keyrings/docker.asc
echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] \
https://download.docker.com/linux/ubuntu $(. /etc/os-release && echo $VERSION_CODENAME) stable" \
  > /etc/apt/sources.list.d/docker.list
apt update && apt install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
usermod -aG docker syncwatch

# 2 GB of swap: a Rust build on 2 vCores can otherwise hit the memory ceiling
fallocate -l 2G /swapfile && chmod 600 /swapfile && mkswap /swapfile && swapon /swapfile
echo '/swapfile none swap sw 0 0' >> /etc/fstab

ufw allow 22/tcp && ufw allow 80/tcp && ufw allow 443/tcp && ufw --force enable
```

Log out and back in as `syncwatch` (the group change needs a new session).

## 2. Code and configuration

```bash
git clone https://github.com/sberete/ft_transcendence.git
cd ft_transcendence
git checkout deploy-prod
git merge --ff-only ai-bot      # fast-forward: ai-bot is ahead of deploy-prod
cp .env.example .env
```

Fill `.env`. Production values:

| Variable | Value |
|---|---|
| `DOMAIN` | the domain, without `https://` |
| `POSTGRES_PASSWORD` | long and random (`openssl rand -base64 24`) |
| `MONITORING_DB_PASSWORD`, `GRAFANA_ADMIN_PASSWORD` | same treatment |
| `BACKEND_URL` | `https://<domain>/api` |
| `FRONTEND_URL` | `https://<domain>` |
| `GEMINI_API_KEY` | the film bot's key (optional: without it the bot says it is off) |
| `GOOGLE_*`, `GITHUB_*` | OAuth client id/secret, optional |

Then lock the file down: `chmod 600 .env`.

## 3. First start

```bash
docker compose -f docker-compose.yml -f docker-compose.prod.yml up -d --build
docker compose logs -f caddy     # wait for "certificate obtained successfully"
```

Migrations run by themselves when the backend starts. The site answers on
`https://<domain>` as soon as Caddy has the certificate.

## 4. OAuth callbacks

In the Google and GitHub consoles, set the callback URL to:

```
https://<domain>/api/auth/oauth/google/callback
https://<domain>/api/auth/oauth/github/callback
```

Without this, the OAuth buttons fail in production while everything else works
— the classic deployment oversight.

## 5. Verification, in order

1. `https://<domain>` loads with a valid certificate (no warning).
2. Sign up, sign out, sign in.
3. Open a film: it plays (the archive's MP4 over HTTPS).
4. Create a room, join it from a second browser, check that play/pause stays in
   sync and the chat works (that is the WebSocket, the part a proxy usually
   breaks).
5. "Forgot my password": `docker compose logs backend | grep reset-password`
   gives the link (see the limit below).
6. `https://<domain>/status` and the health check.
7. Monitoring: `ssh -L 3001:127.0.0.1:3001 syncwatch@<server>`, then
   `http://localhost:3001` for Grafana.

## 6. Backups, and getting them off the server

The `backup` service already dumps the database and the uploads every 24 h into
the `backup_data` volume (7 days of retention, each dump verified before being
published). That protects against a bad migration, not against losing the VPS.

Copy them elsewhere, from the server, daily:

```bash
# on his own machine, pulling from the server (no key to install on the server)
rsync -av --delete syncwatch@<server>:/var/lib/docker/volumes/ft_transcendence_backup_data/_data/ ~/syncwatch-backups/
```

A cron entry on the laptop, or `rclone` to any object storage, both work. Test
the restore at least once, following [`backup-restore.md`](backup-restore.md).

## 7. Updates and rollback

```bash
git pull
docker compose -f docker-compose.yml -f docker-compose.prod.yml up -d --build
```

Rollback: `git checkout <previous-commit>`, then the same `up -d --build`. The
database only moves forward, so a rollback across a migration needs the
matching dump from section 6.

## Known limits at this point

- **Password reset has no mail server.** The single-use link is written to the
  backend log. Fine for a demo, not for real visitors: a transactional relay
  (Brevo's free tier, or OVH's SMTP) plus the `lettre` crate and four
  `SMTP_*` variables replace the one `log::info!` call in `src/auth/reset.rs`.
- **One server, no redundancy.** A reboot is a short outage; the stack comes
  back on its own (`restart: unless-stopped`).
- **The monitoring is local only** (127.0.0.1), reachable through an SSH
  tunnel. Deliberate: no dashboard on the public internet.
